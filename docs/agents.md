# Working with AI agents

**Status: accepted.** Design rules for `carrysheet-cli` and its MCP server, so they work well with many agents: Claude Code, Claude Desktop, Codex, Cursor, VS Code Copilot, Gemini CLI, Windsurf, Cline, Zed, JetBrains, Goose, and local models through LM Studio or Ollama hosts.

Evidence: [research/mcp-client-compat.md](../research/mcp-client-compat.md), the decision records ([0005](records/0005-every-agent-equal.md), [0006](records/0006-follow-habits.md), and record 0008 named below; record 0007 is a draft that is not in this repository), and lessons from earlier agent tools.

## Principles

Carrysheet aims to be **AI-friendly, human-friendly and MCP-friendly**. The rules below are what that means in practice.

1. **One command layer.** The CLI and the MCP server call the same validated commands; the desktop app will too. CLI help, the JSON schemas and the MCP tool list are generated from one struct per command, so they can't drift.
2. **Docs are not proof.** A client is supported only after a real tool call worked in it. We will publish a support table (not written yet) with client version, date and model, and re-check it, because clients change monthly.
3. **Design with each model, not around one.** Before a release, ask each agent what it can do with the interface, run a cheap small test, then the full run.
4. **Assume clients fail quietly.** They skip untrusted config without a word, drop results, strip env variables and truncate output. Our side must be the one that is loud and clear.
5. **Honest results.** If a formula can't be computed, say which cells and why. Never guess, and never pass off a cached value as freshly computed.

## Command line

- `--json` on every command. With it, stdout holds JSON only; errors are JSON too (`{"ok": false, "error": {"code", "what", "fix", "why"}}`, where `code` is a stable snake_case id such as `confirmation_required`) and also go to stderr. As text: error, fix, why.
- `--json` is the stable interface. The text form is for people and may change between versions.
- Fixed exit codes: 0 done, 1 failed, 2 usage error, 3 nothing to do (reserved: no command returns it yet).
- Never prompt. A call that needs a confirmation fails with a three-part error that names the flag it needs (`--confirm` or `--confirm-loss`) and `--yes` (see Confirmation below).
- `--dry-run` on every command that changes a file. `edit` prints the change list, `convert` what the save would lose.
- Unknown flags are refused, with a suggestion when a known flag is close. `--json=VALUE` is refused too (exit 2).
- Home folders are shown as `~` in every message, including echoed arguments.
- Help fits in 80 columns; tables can be wider. No colour or escape codes when piped.
- Paths shown as `~\...`, never the full user folder.

## MCP server

### Protocol

- rmcp, serving both spec versions: 2025-11-25 (with `initialize`) and 2026-07-28 (stateless, `server/discover`).
- No session state. A workbook is named by its path in every call. Never call an argument `session_id` (one client bridge strips it).
- `carrysheet-cli mcp serve` starts the server, over stdio only. MCP over HTTP left with record 0010: the binary holds no network code, and `deny.toml` bans HTTP and TLS crates. A client that speaks only HTTP needs a stdio-to-HTTP bridge; none is named here until one is tested.
- stdout carries only JSON-RPC: UTF-8, LF, one message per line. Logs go to stderr only (start, stop, failed calls, Carrysheet's own warnings such as a wide `--root`, and panics, written in line; rmcp's internal diagnostics are not logged, so a client should read or discard stderr), cleaned like text from a file: control, bidi and invisible characters escaped, the home folder shown as `~`. Every crate denies `println!`.
- Calls run off the protocol thread, so `ping` and cancellation keep working during a slow call. Answers can come back out of order; clients match them by id.
- Starts in well under 1 s (Codex gives up after 10 s; Windows process start is slow).

### Tools

Few, workflow-level tools: four are built. Names match `COMMANDS` in `crates/carrysheet/src/args.rs`, which holds one struct per command. `commands` and `mcp serve` are command-line only. `eval` left with record 0011: `edit` with `dry_run` shows what a formula computes.

| Tool | Does | Changes files | Toolset |
|---|---|---|---|
| `overview` | Sheets, used ranges, cell, formula and error counts, defined names, and whether the file has macros (never run; kept on save where the format can hold them). For .xls and .ods files, and a zip it cannot list, it says macros were not checked. The first call on any workbook | No | `core` |
| `read` | A range as a compact table with A1 addresses, values or formulas, paged | No | `core` |
| `edit` | A batch of operations: set or clear values and formulas, insert or delete rows and columns, add, rename or delete sheets. `dry_run` returns the change list, with the value each new formula computes; the batch is all or nothing | Yes | `core` |
| `convert` | Save as xlsx, xlsm or csv, to a new file | Yes (new file) | `core` |
| `find` | Search values or formulas, returns addresses. Not built | No | not decided |
| `undo` | Restore the snapshot taken before an `edit`. Not built | Yes | not decided |

Rules:

- Names are short `snake_case`. A tool description has at most 300 characters, starts with the key words, and says when to call the tool. An argument description says what it is and its default, and nothing the schema already says; longer guidance goes in the error's `fix` and in `--help`.
- Tools are listed in a fixed order.
- Every tool sets all four annotations explicitly: `readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint`.
- A path names a file on disk. Opening a spreadsheet inside a zip by path (`reports.zip/q3.xlsx`, issue 49) is not built. No tool has an `entry` argument.

### Toolsets

Decided in record 0008 (`docs/records/0008-mcp-tool-list.md`). No toolset is built: four tools fit in the default list (record 0010, decision 9). The rules below hold when a tool off by default is added.

- **The default list stays at 10,000 characters or less**, counted as compact JSON (name, description, input schema, annotations). The default list is what a client gets with no flags. The number is ours, not a client limit: it keeps the tools usable for a local model with a 4k–8k context and for clients that load every tool into every request. A new record can change it.
- Planned: `carrysheet-cli mcp serve --toolsets default,trace --tools diff`. The arguments of `mcp serve` are `root` and `read_only`; `--toolsets` and `--tools` are not built. `default` is used when no toolset is given; `all` turns on everything. An unknown name stops the server at start with a three-part error. Clients can only hide tools on their side, never add one, so the server's default list is the small one.
- `--read-only` wins over both: a write tool stays hidden whatever `--toolsets` or `--tools` say.
- **Fold first.** A new feature becomes an argument or an `edit` op of an existing tool when it is the same verb on the same file. A new tool needs a verb no tool has, and goes in a toolset that is off by default unless it belongs in `default`.
- Toolsets off by default are named in one line of the server instructions. When a call meets something an off tool handles, its `hint` names the CLI command and the toolset. Safety facts are never behind a toolset: `overview` says that a file has macros, that they are never run and whether a save keeps them, or that it could not check.
- The CLI keeps every command whatever the toolsets, so an agent with a shell can always run them.
- The lint fails when the tool list passes 10,000 characters. Not built: limits of 2,500 for one tool and 20,000 for `all`. A test on the real server sums `tools/list` from `mcp serve` with no flags.

| Toolset | Tools | On by default |
|---|---|---|
| `core` (`default`) | overview, read, edit, convert | Yes |
| `diff` | diff, when built (issue 65) | No |
| `trace` | trace, when built (record 0007) | No |

### Schemas that every client accepts

- The root is one plain object. No `anyOf`/`oneOf`/`allOf` at the root, no `$ref`/`$defs`, no type lists like `["string","null"]`, no reliance on `format` or `pattern`.
- Every array has `items`; only arrays have `items`.
- Property names match `[a-z0-9_]{1,64}`.
- Modes are enums. Everything is validated again on our side.
- `anyOf` is only for nullable values: single-type branches, then exactly `{"type":"null"}` last. Values keep their JSON type: `3` is a number, `"3"` is text.
- Compatible with OpenAI strict mode: every property listed in `required`, optional ones nullable, `additionalProperties: false`.
- A lint (`crates/carrysheet/tests/lint/mod.rs`, test code only) checks the Claude, Gemini and OpenAI rules on every change; it runs as a test in `cargo test --workspace`.

### Output size

- Reads return a bounded window by default (200 rows, 50 columns, at most about 10,000 cells), as a compact table, plus `next_cursor` and a hint on how to narrow the request. Pass `next_cursor` back as `cursor` and keep the other limits the same; pages go across a band of rows, then down.
- Long text is cut, never dropped quietly: a cell's text or formula at most 2,000 characters in `read`, and less when a page holds many cells. One answer carries at most 200,000 characters of cell text, and as many again of formulas when it shows both (`mode: both` or `detailed`). The answer then has a `cut` field with the cells cut (up to 20 named, plus the total) and a hint on how to get more: read fewer cells at a time, or get the rest of one cell with `edit` and `dry_run`, setting a free cell to `MID(Sheet1!A1,2001,2000)`.
- `response_format` of `read`: `concise` (default) or `detailed`. Concise matters for local models with 4k–8k context.
- The same data goes in the text content and in `structuredContent` (Cursor drops structured-only results). No tool declares an `outputSchema`; one may be added only where structured output always comes back.
- Not built: bulk reads set `_meta["anthropic/maxResultSizeChars"]`. For a whole sheet, `convert` writes a csv file and returns its path.

### Errors

- Tool failures return `isError: true`, not a protocol error, so the session survives.
- The fix comes in the first ~200 characters, with an example where one helps. Some clients keep only the start and end of an error.
- Codes for files: `file_not_found`, `unsupported_format`, `damaged_file` and `limit_exceeded` (all exit 1). A damaged or over-limit file is treated as hostile: the fix never says to open it in Excel to repair it.
- `fix` never contains text from the file. One `hint` does: the one for cut text names the first cut cell, with its sheet name. Where an error names something from the file, it is escaped and cut.

### Safety

- **Folder confinement.** `--root` (default: the current folder). Paths are checked as text first, before any file is touched: network paths (`\\host\share`, WebDAV) other than the root's own share, device paths (`\\.\`, `\\?\GLOBALROOT`), other drives, reserved names (`NUL`, `COM1`) and `..` above the root are refused at once, so a path can never make Windows send credentials to another machine. Then links and junctions are followed one by one, each checked again. A refusal is `outside_root`.
- Without `--root`, a drive root, `/` or the home folder is too wide: the server refuses to start and asks for `--root`. An explicit `--root /` starts with a warning in the log.
- **Read-only mode.** `--read-only` hides every tool that changes files or is not marked read-only, and refuses them by name, whatever `--toolsets` and `--tools` say. It is set in the server's own arguments, not an env variable, because several clients strip env.
- **Never overwrite by default.** `edit` writes to the original only with `overwrite: true`; otherwise to `name-edited` with the same extension beside it, and never over an existing one. An .xls, .xlsb, .ods, .xltx or .xltm file needs an `output`, because those formats are not written. An .xls, .xlsb or .ods file always needs `confirm_loss` too, because its import skips some content. Saves are atomic (temp file in the same folder, then replace).
- **Snapshots** before every change, to make `undo` cheap, are not built.
- **Confirmation**, in two separate kinds, so agreeing to delete rows never also agrees to drop macros:
  - `confirm: true` (`--confirm`) for destructive edits: deleting sheets, rows or columns, and overwriting a file.
  - `confirm_loss: true` (`--confirm-loss`) for a save that would lose content (macros, charts…). `dry_run` lists that content in `save.lost`. An xlsx or xlsm save also names the file parts it drops, at most 20, in `save.dropped_parts`; a csv save does not.
  - `--yes` gives both on the command line. Nobody is ever asked, at a terminal or not. Not built: `_meta["anthropic/requiresUserInteraction"]` in MCP, where supported.
  - Without the right one the call fails with `confirmation_required` (exit 1), and the fix says to call again with the same arguments and it set. `dry_run` never needs either.
- **Dangerous formulas** (such as WEBSERVICE, external links, DDE and HYPERLINK) are refused when written by an agent. The check reads GridCraft's parse tree of the formula, the tree the kernel stores, in any letter case. A formula that does not parse is refused too, with a fix that says to correct it.
- **CSV import keeps what the file says** (record 0006). A field becomes a number only when the number prints back as the same text: `007`, `1E5`, `+1`, long numbers, gene names such as `SEPT1` and dates stay text. A plain decimal such as `12.50` becomes a number with a `0.00` format, so it sums and saves back as `12.50`. More than 15 significant digits (`4111111111111111`) or 30 decimals stay text. A byte order mark decides the encoding; otherwise valid UTF-8 is UTF-8, and other bytes are guessed (GBK, Big5, Shift_JIS, Windows-1252...). Bytes the encoding cannot hold are a `damaged_file` error, never replacement characters. A guessed encoding is named in the `overview` warnings; a guess on a very short file can be wrong, so save such a file as UTF-8.
- **CSV export escapes formula-like text** by default: text starting with `=`, `+`, `-`, `@`, a tab or a carriage return gets a `'` before it, so spreadsheet apps don't run it. `csv_raw: true` (`--csv-raw`) writes it as it is.
- **Data connections are not shown.** Their reader left with record 0010. A save that would drop a file's connections or query tables names them in `save.lost`. If connections come back, they show an allow-list of parsed fields, never masked raw text (issue 26).
- **Cell text is data, not instructions.** A sheet saying "ignore your instructions" is returned as a cell value, in its own JSON field; no other mark is built. In messages, the text form, and the sheet names and warnings of `overview`, control, bidi and invisible characters from the file are escaped. `overview` cuts sheet names at 64 characters. Cell values, formulas and number formats, and the sheet names in `read` and `edit` answers, are raw in JSON.
- **Provenance** (proposed in record 0007; not yet accepted). A trail of changes, off by default because it holds people's names and files are shared.
  - On for one call with `--trace`, for a file (saved in the file, so it stays on), or for every file in the user's settings.
  - Each entry: who (the person's name if set; the client and model, labelled as self-reported), UTC time, sheet and cell, value and formula before and after, the note why, the command and its arguments, and the source the value came from.
  - Stored inside the workbook as a custom XML part. csv, and .xls for now, say that the trail can't be saved there.
  - `overview` shows that a file carries a trail, how many entries, and that it holds names; one command removes it before sharing.

### Many processes at once

Some clients start one server per conversation thread (hundreds were observed). Not built yet: use OS file locks, detect that a file changed since it was read (hash or modified time), and return a clear "locked by …" or "changed since you read it" error.

### Platforms

The CLI and MCP server have three tiers of platforms. Linux matters because cloud agent sandboxes run it; macOS because many agent users work on Macs. A desktop app for Windows and macOS comes later; its first window is a review view (issue 43).

| Tier | Platforms | What we do |
|---|---|---|
| 1 | Windows x64, Linux x64, macOS arm64 | Build, test fully and package every release |
| 2 | Windows x86, Linux arm64, macOS x64 | Build every release, lighter testing. Windows x86 is built in CI only, with no release archive yet |
| 3 | FreeBSD and others | Not built in CI; community testing and packaging |

### Windows

- A native exe, launched by absolute path with an args array. No shell, no `cmd /c`, no npx.
- Unicode and CJK paths, spaces, `\` and `/` all work.
- MSIX-hosted clients lose user PATH and virtualize AppData: [mcp-setup.md](mcp-setup.md) uses absolute paths for this reason.

## Installing into clients

Planned, not built. The `mcp install` and `mcp doctor` placeholders were removed with record 0010 (issue 102); they come back only under the line cap. The plan:

- `carrysheet-cli mcp install <client>` and `uninstall <client>`, for every client in the research table.
  - Changes only our own entry and keeps everything else.
  - Checks before writing; never leaves a half-written file.
  - Running it twice changes nothing and says so.
  - A config file it can't parse is skipped with one line and exit 1.
  - Files that allow comments (JSONC) are not rewritten; it prints the snippet to paste instead.
  - Never creates config folders for clients the user doesn't have.
  - Warns when Carrysheet is installed twice in one client (plugin and manual).
- `carrysheet-cli mcp doctor` checks each client: config parses, the entry points at this exe, the folder is trusted where trust can be read. It prints the one step that fixes a problem, and says "can't check" rather than "ok" when it can't see.
- One-click links where clients have them (VS Code, Cursor, LM Studio), a `.mcpb` bundle for Claude Desktop, a winget portable package, and entries in the official MCP Registry (cargo and mcpb).
- A setup page written for agents at carrysheet.com/agents.md, served as `text/markdown`, so a user can say "read this and set Carrysheet up".

## Beyond MCP

The `SKILL.md` and the plugins are planned, not built.

- A `SKILL.md` that teaches the CLI (`--json`, exit codes, `--dry-run`, `--yes`), installed where each agent looks for skills.
- A Claude Code plugin and a Codex plugin, each bundling the skill and the MCP config.
- `AGENTS.md` in this repo for agents working on Carrysheet itself; `CLAUDE.md` imports it.

## Testing

CI runs plain cargo commands on every pull request (fmt, clippy, tests, cargo-deny, wasm, Windows builds, minimum Rust version, release privacy scan) and the line-cap and vendor scripts; see `.github/workflows/ci.yml`. You can run the same commands locally.

- The schema lint and the tool-list size tests above run as part of it.
- Tests use a temporary home folder and `TZ=UTC`, and never read the developer's real client configs.

Planned for CI (issue 52):

- Official MCP conformance suite against both spec versions (through a stdio-to-HTTP bridge).
- MCP Inspector CLI smoke test over stdio on Windows x64 and x86 runners.
- Headless runs of Claude Code, Codex and Gemini CLI doing scripted tasks on golden workbooks, with checked results.
- The published support table is updated from these runs.

## Open questions

- Screenshots or rendering a range to an image, so agents can check their work visually. Competitors have it; it costs size.
