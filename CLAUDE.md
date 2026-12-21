# powerCon — instructions for agents

powerCon records electricity meter readings and shows consumption and costs. A Rust app built after the conventions of the `rust-app`, `rust-ui` and `rust-release` skills.

## Start every session here

1. Read `ROADMAP.md` (milestones, what is next), `docs/concept.md` and `docs/decisions.md`.
2. Run `cargo xtask ci` before changing anything.
3. Autonomous release loop: **off** (no commit, push or tag without the owner).
4. The owner writes German → answer in German. Code, comments, docs, commit messages, the CHANGELOG and the command line are English. UI texts are German and English, only in `frontend/src/locales`, never in a component.

## Never crash

- No `unwrap`/`expect`/`panic!`/`unreachable!`/`todo!`/`unimplemented!` in non-test code, no `unsafe`. Every crate root and `main.rs` starts with the `#![deny(clippy::unwrap_used, …)]` block.
- Errors are `Result` with the crate's error type and `?`.
- Command params, the config file and everything a database returns are hostile input: `get()` instead of `[i]`, checked arithmetic, caps on sizes.
- Every crash fix lands with a regression test.

## Hard rules

- Readings are whole watt-hours, prices whole millionths of a euro per kWh. Never floating point in the model or a database.
- Rust core, thin frontend: all calculations are in `crates/model`; the frontend shows state and calls commands.
- `sqlx` and its async runtime stay inside `crates/store` (D6). C code only as bundled SQLite (D3) and the system webview.
- The database password lives only in the system keychain: never in a config file, log, error text, fixture or commit.
- Never touch the real home in tests. Test databases run in containers on ports 20000–29999.
- Works on Linux (GNOME and KDE), macOS and Windows.
- Every asset file has a row in `ATTRIBUTION.md`. `frontend/src/plugins` is a copy of the design system: change it in the `rust-ui` skill, not here.

## Architecture (see docs/architecture.md)

`model` (L0) ← `store` (L1) ← `engine` (L2) ← `src-tauri` (L3) ← `apps/*`; `frontend/` sits on the shell. Everything the user can do is a `CommandSpec` in `crates/engine/src/cmd/`, called by id through `Session::run`.

## Quality gate

`cargo xtask ci` (fmt, frontend, clippy -D warnings, tests, assets, layers, command line) before every commit. After a change in `crates/store` also `cargo xtask databases` (needs Docker).

## Running

- `cargo xtask frontend && cargo run -p powercon`: the window (it embeds `frontend/dist`).
- `cargo run -p powercon-cli -- commands | run <id> [<json>]`
- `cd frontend && npm ci && npm run dev`: the window in a browser with made-up data from `src/mock.ts`.
