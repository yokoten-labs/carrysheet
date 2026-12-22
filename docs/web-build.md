# Building for the browser

The planned web converter and web trial will run our libraries in the browser as
WebAssembly (target `wasm32-unknown-unknown`).

## What builds

Every library in `crates/` builds: today that is carrysheet.
carrysheet-cli does not, and does not need to: it is a terminal program with an MCP server.

    rustup target add wasm32-unknown-unknown   # once
    cargo wasm-check

`cargo wasm-check` is an alias in `.cargo/config.toml`. It builds the whole
workspace except the programs. A new library is checked with no change; a new
program must be added to the alias's `--exclude` list.

`cargo build --workspace --target wasm32-unknown-unknown` fails: rmcp, used
only by carrysheet-cli, turns on uuid's random UUIDs, and uuid has no source
of random numbers there. The libraries need no uuid.

## Known limits

- **A panic stops the module.** On this target a panic aborts, so the
  kernel's `catch_unwind` around GridCraft does not help there. Run parsing
  in a Web Worker and treat a dead worker as a bug to report.
- **No files.** `std::fs` calls return an error. The libraries do not use
  them: `carrysheet::run` takes the file's bytes and gives back an `Answer`
  with the bytes to save. File access is in the program
  (`apps/carrysheet-cli/src/files.rs`).
- **One thread.** Nothing in the libraries starts a thread.
