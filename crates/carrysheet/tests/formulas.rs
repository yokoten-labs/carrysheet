//! Formula results against Excel's documented behaviour. Each line of a
//! `.jsonl` file in `data/formulas` or a folder below it is one case:
//! `{"id", "formula", "expect", "source"}`, with `cells` ({"A1": "typed input"}),
//! `at` (the formula's cell, default AA1), `spill` ([rows, columns], needed when
//! the result spills), `tolerance` (absolute, for a page that rounds; the
//! default is 1e-9 of the value) and `date1904` (true for a workbook that counts
//! dates from 1904). `source` is the public page or specification the expected
//! value comes from. Inputs are typed as in Excel: `'12` is text. A case or file
//! that is not well formed fails: nothing is skipped.

mod common;

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use carrysheet::Kernel;
use gridcraft_engine::core::{CellRef, DateSystem, Value};
use gridcraft_engine::{Session, active_sheet};
use serde::Deserialize;
use serde_json::{Value as Json, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    #[serde(default)]
    cells: BTreeMap<String, String>,
    formula: String,
    expect: Json,
    source: String,
    at: Option<String>,
    spill: Option<[u32; 2]>,
    tolerance: Option<f64>,
    #[serde(default)]
    date1904: bool,
}

fn to_json(value: &Value) -> Json {
    match value {
        Value::Empty => Json::Null,
        Value::Number(number) if number.is_finite() => json!(number),
        Value::Text(text) => json!(text.to_string()),
        Value::Bool(flag) => json!(flag),
        Value::Error(error) => json!({ "error": error.to_string() }),
        // An infinite number or an array in one cell: never equal to a case.
        other => json!({ "not a cell value": format!("{other:?}") }),
    }
}

/// Types the case's cells, then its formula, and reads the result: one
/// value, or the rows it spills over.
fn compute(case: &Case) -> Result<Json, String> {
    let target = case.at.as_deref().unwrap_or("AA1");
    let start = CellRef::parse(target).ok_or_else(|| format!("{target} is not a cell"))?;
    if case.cells.keys().any(|name| CellRef::parse(name) == Some(start)) {
        return Err(format!("{target} is both an input and the formula's cell"));
    }
    let mut session = Session::new();
    session.new_workbook();
    if case.date1904 {
        let document = session.active_mut().ok_or("no workbook")?;
        Arc::make_mut(&mut document.wb).date_system = DateSystem::D1904;
    }
    // `edit` sets a formula with this command too.
    for (name, input) in case.cells.iter().chain([(&target.to_owned(), &case.formula)]) {
        session
            .execute_headless("cell.set", json!({ "cell": name, "input": input }))
            .map_err(|error| format!("{name} does not take {input}: {error}"))?;
    }
    let sheet = active_sheet(&session).ok_or("no sheet")?;
    let read =
        |row, col| to_json(&sheet.value(CellRef { row: start.row + row, col: start.col + col }));
    let range = sheet.spill_ranges.get(&start).filter(|range| !range.is_single());
    let spill = range.map(|range| [range.height(), range.width()]);
    if spill != case.spill {
        let (have, want) = (json!(spill), json!(case.spill));
        return Err(format!("gave {}, spill {have}, not {want}", read(0, 0)));
    }
    let Some([rows, columns]) = spill else { return Ok(read(0, 0)) };
    Ok((0..rows).map(|row| (0..columns).map(|col| read(row, col)).collect::<Json>()).collect())
}

fn is_same(have: &Json, want: &Json, tolerance: Option<f64>) -> bool {
    match (have, want) {
        (Json::Array(have), Json::Array(want)) => {
            have.len() == want.len()
                && have.iter().zip(want).all(|(have, want)| is_same(have, want, tolerance))
        }
        (Json::Number(have), Json::Number(want)) => {
            let (have, want) =
                (have.as_f64().unwrap_or(f64::NAN), want.as_f64().unwrap_or(f64::NAN));
            // A tolerance never hides more than half of the value, as 0.005 does for 0.01.
            let half = if want == 0.0 { f64::INFINITY } else { want.abs() * 0.51 };
            (have - want).abs() <= tolerance.map_or(want.abs() * 1e-9, |given| given.min(half))
        }
        _ => have == want,
    }
}

/// Runs one line of a case file. The error says what is wrong with the
/// result, or with the case.
fn check_line(line: &str, ids: &mut HashSet<String>) -> Result<(), String> {
    let case: Case =
        serde_json::from_str(line).map_err(|error| format!("not a case: {error}: {line}"))?;
    let fail = |why: String| Err(format!("{}: {}: {why} ({})", case.id, case.formula, case.source));
    if !ids.insert(case.id.clone()) {
        return fail("the id is used twice".to_owned());
    }
    if !case.formula.starts_with('=') {
        return fail("the formula does not start with =".to_owned());
    }
    if case.source.trim().is_empty() || case.source.to_lowercase().starts_with("unverified") {
        return fail("the expected value has no source".to_owned());
    }
    if case.tolerance.is_some_and(|given| given <= 0.0 || given > 0.01) {
        return fail("the tolerance is not above 0 and at most 0.01".to_owned());
    }
    // The limits of one command. A result after a limit ran out does not count.
    let kernel = Kernel::new();
    kernel.begin_call(None);
    let have = compute(&case);
    if let Err(error) = kernel.end_call() {
        return fail(error.to_string());
    }
    match have {
        Err(why) => fail(why),
        Ok(have) if is_same(&have, &case.expect, case.tolerance) => Ok(()),
        Ok(have) => fail(format!("gave {have}, not {}", case.expect)),
    }
}

/// Runs every case file in `folder` and below. Adds what is wrong to
/// `failures` and returns the number of cases.
fn check_folder(folder: &Path, ids: &mut HashSet<String>, failures: &mut Vec<String>) -> usize {
    let entries = std::fs::read_dir(folder).expect("a case folder");
    let mut paths: Vec<_> = entries.map(|entry| entry.expect("a folder entry").path()).collect();
    paths.sort();
    let mut count = 0;
    for path in paths {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if path.is_dir() {
            count += check_folder(&path, ids, failures);
        } else if name.ends_with(".jsonl") {
            let text = std::fs::read_to_string(&path).expect("a case file");
            let before = count;
            for (index, line) in text.lines().enumerate().filter(|(_, line)| !line.is_empty()) {
                count += 1;
                if let Err(why) = check_line(line, ids) {
                    failures.push(format!("{name}:{} {why}", index + 1));
                }
            }
            if count == before {
                failures.push(format!("{name} holds no cases"));
            }
        } else if name != "NOTICE" {
            failures.push(format!("{name} is not a .jsonl case file, so its cases do not run"));
        }
    }
    count
}

#[test]
fn formulas_match_documented_results() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/formulas");
    let mut failures = Vec::new();
    let count = check_folder(&folder, &mut HashSet::new(), &mut failures);
    assert!(count > 0, "no cases were read");
    assert!(
        failures.is_empty(),
        "{} problems in {count} cases:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The runner itself: each of these must fail, and say why.
#[test]
fn wrong_cases_fail() {
    let check = |fields: &str| {
        let line = format!(r#"{{"id":"a","cells":{{"A1":"2"}},"source":"a page",{fields}}}"#);
        check_line(&line, &mut HashSet::new())
    };
    for right in [
        r#""formula":"=A1/3","expect":0.6666666666666666"#,
        r#""formula":"=A1/300","expect":0.01,"tolerance":0.005"#,
        r##""formula":"=A1/0","expect":{"error":"#DIV/0!"}"##,
        r#""formula":"=SEQUENCE(2,2)","spill":[2,2],"expect":[[1,2],[3,4]]"#,
        r#""formula":"=DATE(1904,1,2)","date1904":true,"expect":1"#,
    ] {
        assert_eq!(check(right), Ok(()), "{right}");
    }
    for (wrong, why) in [
        (r#""formula":"=A1","expect":3"#, "a: =A1: gave 2.0, not 3 (a page)"),
        (r#""formula":"=A1","expect":2.00000001"#, "gave 2.0"),
        (r#""formula":"=A1","expect":"2""#, "gave 2.0, not \"2\""),
        (r#""formula":"=A1=2","expect":1"#, "gave true, not 1"),
        (r##""formula":"=A1/0","expect":{"error":"#N/A"}"##, "gave {\"error\":\"#DIV/0!\"}"),
        (r#""formula":"=SEQUENCE(2,2)","expect":1"#, "gave 1.0, spill [2,2], not null"),
        (r#""formula":"=SEQUENCE(1,2)","spill":[1,2],"expect":[[1,3]]"#, "gave [[1.0,2.0]]"),
        (r#""formula":"=A1","spill":[1,2],"expect":[[2,null]]"#, "gave 2.0, spill null"),
        (r#""formula":"=A1","expect":9,"tolerance":10"#, "tolerance"),
        (r#""formula":"=A1","expect":2,"tolerance":-1"#, "tolerance"),
        (r#""formula":"=A1/300","expect":0.001,"tolerance":0.01"#, "gave 0.006"),
        (r#""formula":"=A1","expect":2,"tolerence":1"#, "unknown field `tolerence`"),
        (r#""formula":"=A1""#, "missing field `expect`"),
        (r#""formula":"=A1","expect":3,"expect":2"#, "duplicate field `expect`"),
        (r#""formula":"2","expect":2"#, "does not start with ="),
        (r##""formula":"=1+*2","expect":{"error":"#NAME?"}"##, "problem with this formula"),
        (r#""formula":"=A1","at":"a1","expect":0"#, "both an input and the formula's cell"),
        // Without the limits this is the number.
        (r#""formula":"=SUM(SEQUENCE(1048576,3))","expect":4947803897856"#, "#NUM!"),
    ] {
        let error = check(wrong).expect_err(wrong);
        assert!(error.contains(why), "{wrong}: {error}");
    }

    let folder = common::scratch("formulas");
    let case = r#"{"id":"a","formula":"=1","expect":1,"source":"a page"}"#;
    let guess = r#"{"id":"b","formula":"=1","expect":1,"source":"Unverified: memory"}"#;
    std::fs::create_dir(folder.join("below")).unwrap();
    for (name, text) in [
        ("empty.jsonl", "\n"),
        ("NOTICE", "a license"),
        ("guess.jsonl", guess),
        ("other.json", case),
        ("below/twice.jsonl", &format!("{case}\n{case}\n{{\n")),
    ] {
        std::fs::write(folder.join(name), text).unwrap();
    }
    let mut failures = Vec::new();
    assert_eq!(check_folder(&folder, &mut HashSet::new(), &mut failures), 4);
    std::fs::remove_dir_all(&folder).unwrap();
    let whys = [
        "twice.jsonl:2 a: =1: the id is used twice",
        "twice.jsonl:3 not a case",
        "empty.jsonl holds no cases",
        "guess.jsonl:1 b: =1: the expected value has no source",
        "other.json is not",
    ];
    assert_eq!(failures.len(), whys.len(), "{failures:?}");
    for (failure, why) in failures.iter().zip(whys) {
        assert!(failure.starts_with(why), "{failure}");
    }
}
