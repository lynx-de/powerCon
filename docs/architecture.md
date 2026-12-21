# powerCon: architecture

> **Last reviewed:** 2026-12-21 · **Last updated:** 2026-12-21 · **Change:** minor (M1)

State of the code. What is planned is in `concept.md` and `../ROADMAP.md`.

## Crates

| Layer | Crate | Job |
|---|---|---|
| L0 | `powercon-model` (`crates/model`) | circuits, meters, readings, reading years |
| L1 | `powercon-store` (`crates/store`) | SQLite through `sqlx`, migrations in `migrations/sqlite` |
| L2 | `powercon-engine` (`crates/engine`) | `Session`, command registry |
| L3 | `powercon-shell` (`src-tauri`) | Tauri 2 shell, no logic |
| apps | `powercon`, `powercon-cli` | window and command line |

A crate depends only on lower layers, and nothing below L3 uses Tauri or GTK. `cargo xtask layers` checks it from each `Cargo.toml`.

## Commands

Every action is a `CommandSpec` in `crates/engine/src/cmd/`. The window and the command line call it by id through `Session::run`, which turns an escaped panic into an error. `powercon-cli commands` lists them with their params: `app.version`, `circuit.*`, `meter.*`, `reading.*`, `consumption.years`.

- Values are JSON objects by register, `{"1.8.0": Wh}` or `{"1.8.1": Wh, "1.8.2": Wh}`. They set the kind of a meter; there is no separate field for it. HT and NT are assigned when consumption is calculated, so swapping them needs no change to the readings.
- A command that changes data loads the circuit, applies the change in memory, runs `model::check` over all its meters and readings, then writes. All of it is one transaction.
- Deleting a circuit with meters or a meter with readings needs `"confirm": true`; without it the error names what goes with it.

## Data

- One SQLite file, `powercon.db`, in `POWERCON_DATA_DIR` or else in `powercon` below the system's folder for app data. The first command that needs it opens or creates it.
- Every access is a transaction that takes the write lock at once, so the window and the command line can share the file; one waits up to five seconds for the other.
- Tables: `circuit`, `meter` (with start and end readings), `reading` (one per meter and day). Deleting cascades.

## Window

- The shell has one Tauri command, `run`. It calls `Session::run` on a blocking thread, one command at a time. `build.rs` and `src-tauri/capabilities/main.json` allow only this command and no Tauri core API, for the window `main`. The CSP allows only the app's own files, inline styles (Vuetify) and the IPC.
- The shell embeds `frontend/dist`, built by `cargo xtask frontend`.
- `frontend/src/api.ts` is the only way to the commands. `mock.ts` answers in a browser without Tauri.
- `frontend/src/i18n.ts` picks the first system language that has a catalog in `src/locales`, else English, and sets `<html lang>`.
- `frontend/src/plugins` is the unchanged copy of the `rust-ui` design system.
- Accent and font are still the design's own values; reading them from the system comes with M2.

## Revision history

| Date | Kind | Change |
|---|---|---|
| 2026-12-21 | minor | M1: model, storage, commands |
| 2026-12-21 | new | Skeleton of M0 |
