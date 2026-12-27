# powerCon: architecture

> **Last reviewed:** 2026-12-21 · **Last updated:** 2026-12-24 · **Change:** minor (storage changed elsewhere)

State of the code. What is planned is in `concept.md` and `../ROADMAP.md`.

## Crates

| Layer | Crate | Job |
|---|---|---|
| L0 | `powercon-model` (`crates/model`) | circuits, meters, readings, price periods, reading years and their cost, totals of all circuits |
| L1 | `powercon-store` (`crates/store`) | SQLite, PostgreSQL, MySQL and MariaDB through `sqlx`, migrations per kind in `migrations/` |
| L1 | `powercon-update` (`crates/update`) | search, checked download and swap of the program from GitHub releases ([updater.md](updater.md)) |
| L2 | `powercon-engine` (`crates/engine`) | `Session`, command registry |
| L3 | `powercon-shell` (`src-tauri`) | Tauri 2 shell, no logic |
| apps | `powercon`, `powercon-cli` | window and command line |

A crate depends only on lower layers, and nothing below L3 uses Tauri or GTK. `cargo xtask layers` checks it from each `Cargo.toml`.

`cargo xtask ci` also checks that every `lib.rs` and `main.rs` denies the panicking lints and that the `tauri` crate and `@tauri-apps/api` share major and minor version; it builds with `--locked`. `cargo xtask audit` (cargo-deny and `npm audit`) is separate because it needs the network.

## Commands

Every action is a `CommandSpec` in `crates/engine/src/cmd/`. The window and the command line call it by id through `Session::run`, which turns an escaped panic into an error. `powercon-cli commands` lists them with their params: `app.*`, `circuit.*`, `meter.*`, `reading.*`, `price.*`, `consumption.*`, `settings.*`, `storage.*`.

- Values are JSON objects by register, `{"1.8.0": Wh}` or `{"1.8.1": Wh, "1.8.2": Wh}`. They set the kind of a meter; there is no separate field for it. HT and NT are assigned when consumption is calculated, so swapping them needs no change to the readings.
- A command that changes data loads the circuit, applies the change in memory, runs `model::check` over all its meters and readings, then writes. All of it is one transaction.
- `circuit.create` and `circuit.rename` refuse the name of another circuit (D24); the database itself allows it.
- Deleting a circuit with meters or a meter with readings needs `"confirm": true`; without it the error names what goes with it.
- `reading.check` answers what `reading.create` would, without storing: the window calls it while a value is typed.
- `circuit.all` answers all the window shows, in one command and one transaction: three queries per circuit instead of about twenty round trips. An error in the data of a circuit stays with it, and the total then names it. The transaction is begun again after such an error, because PostgreSQL answers nothing more in one with a failed query.
- `Error::to_json` is the error for the window: `{code, args, message}` (D11).

## Data

- One SQLite file, `powercon.db`, in `POWERCON_DATA_DIR` or else in `powercon` below the system's folder for app data, or a database on a PostgreSQL, MySQL or MariaDB server named in the settings. The first command that needs it opens it and creates the tables.
- Every access is a transaction, so the window and the command line can share the data. One that changes data takes the write lock at once and waits up to five seconds for another; on a server the lock is the rows of `_sqlx_migrations` (D19). One that only reads (`Session::read`) sees one state of the data and does not wait for the lock.
- A new SQLite file can be read and written only by its user (Linux and macOS); an existing one keeps its permissions.
- `model::check` allows 1000 meters and 100,000 readings per circuit, `circuit.create` 1000 circuits. `circuit.show` shows data that fails the check too, so it can be corrected, and `circuit.list` and `circuit.all` also more than 1000 circuits, so they can be deleted; `consumption.all` and the total in `circuit.all` refuse them.
- The command line refuses a password in an argument; `run <id> -` reads the params from standard input, up to 1 MiB.
- `Store` holds one connection. One enum over the three kinds of connection runs the same SQL, with `?` turned into `$1` for PostgreSQL. On a server every step has ten seconds, else the server counts as unreachable; a lost connection is opened again at the start of the next transaction, and after a failed attempt the next one waits ten seconds, so a window that sends many commands at once does not wait ten seconds for each. A transaction that is dropped is rolled back at once, so it never holds the lock. A `COMMIT` without an answer is its own error, because the change may be saved; the window then reads the data again.
- When another powerCon has changed the storage, commands on the data are refused until `storage.reopen` (`Session::transaction`, D31); the window calls it by itself.
- `storage.change` can copy the local file to an empty database on a server (`Tx::copy_to`, D30): one transaction, new ids, one round trip per row.
- A query gives at most 200,000 rows; more is an error. The size of a single row has no limit, `sqlx` reads it whole.
- `sqlx` still takes `PGHOSTADDR`, `PGSSLROOTCERT`, `PGSSLCERT`, `PGSSLKEY` and `PGOPTIONS` from the environment, but never a password.
- TLS through rustls with the certificates of the system (D18, D21). The password is in the keychain of the system (`crates/engine/src/keychain.rs`, D20), also after the storage has changed; tests use one in memory.
- Errors of a server keep the text of the server, which may name host and user but never the password. Unreachable, TLS, login, a missing right, "newer version", a database of another program and tables created only half have their own codes.
- Tables: `circuit`, `meter` (with start and end readings), `reading` (one per meter and day), `price` (one period per circuit and day). Deleting cascades.
- Money is whole millionths of a euro. `model` spreads consumption over the days of a price change and rounds once per price segment.

- `cargo xtask databases` runs the storage tests against PostgreSQL, MySQL and MariaDB in Docker containers on ports 25432, 23306 and 23307, with a random password and a certificate made for the run; its key is not written to disk.

- Settings are in `config.json` in `POWERCON_CONFIG_DIR` or else in `powercon` below the system's folder for settings (D12). One that cannot be read can be replaced in the window or with `settings.reset`; the old file is kept.

## Window

- The shell has two Tauri commands. `run` calls `Session::run` on a blocking thread. Commands run at the same time; only those that need the data wait for each other, and so do `storage.check` and `storage.change` (D23). `appearance` reads font, accent colour and light/dark of the system (`src-tauri/src/appearance.rs`): on Linux from `kdeglobals` or `gsettings` and the XDG desktop portal, on Windows and macOS from the system. `build.rs` and `src-tauri/capabilities/main.json` allow only these two and no Tauri core API, for the window `main`. The CSP allows only the app's own files, inline styles (Vuetify) and the IPC.
- `packaging/linux/build-appimage.sh` makes the AppImage from the release binary (D29). The release job in `.github/workflows/ci.yml` builds both in an `ubuntu:22.04` container, so the glibc of that system is the oldest the AppImage runs on. `keep_to_self` (`src-tauri/src/inherit.rs`) keeps its runtime's pipe from child processes.
- One window per data folder (D28, `src-tauri/src/single.rs`): a second start asks the first to come forward and ends with code 0.
- The shell embeds `frontend/dist`, built by `cargo xtask frontend`. A window built without it exits with a message.
- `CHANGELOG.md` is compiled into the engine (`crates/engine/src/changelog.rs`); `app.releaseNotes` gives it to the version entry and the About window (`AboutDialog.vue`) without touching the data. A release without a section there fails the tests.
- The update has one state in the engine (`crates/engine/src/update.rs`): `app.checkUpdate`, `app.installUpdate` and `app.updateStatus`. The window asks for the status while it installs; `VersionEntry.vue` and the dialog show it. At start the window removes what an earlier update left.
- `frontend/src/api.ts` is the only way to the commands. `mock.ts` answers in a browser without Tauri.
- `frontend/src/store.ts` holds the state. After every change it reads all circuits again; the core holds the truth. A circuit whose data cannot be read keeps its error to itself and can be deleted.
- `frontend/src/pages` has one component per page (circuit, "Ablesen", settings), `components` the dialogs and fields.
- `frontend/src/format.ts` turns watt-hours, dates and errors into text and typed text back into whole watt-hours.
- `frontend/src/i18n.ts` takes the language of the settings, else the first system language that has a catalog in `src/locales`, else English, and sets `<html lang>`.
- `frontend/src/look.ts` gives the design system the look of the system; what the system does not name comes from the settings. It is read again when the window gets the focus.
- `frontend/src/plugins` is the unchanged copy of the `rust-ui` design system.

## Revision history

| Date | Kind | Change |
|---|---|---|
| 2026-12-27 | minor | `circuit.all`: the window loads with one command |
| 2026-12-24 | minor | Storage changed by another powerCon, circuits that cannot be read |
| 2026-12-24 | minor | Copy of the local data to a server |
| 2026-12-23 | minor | Update in the window |
| 2026-12-22 | minor | Release notes and About window |
| 2026-12-22 | minor | One window per data folder (D28) |
| 2026-12-22 | minor | Database servers: rights, lost commit, limits, environment |
| 2026-12-21 | minor | Reading without the write lock, file permissions, caps, no password in arguments |
| 2026-12-22 | minor | Release notes and About window |
| 2026-12-21 | minor | M4: database servers |
| 2026-12-21 | minor | M3: prices, cost, totals |
| 2026-12-21 | minor | M2: window, settings, look of the system |
| 2026-12-21 | minor | M1: model, storage, commands |
| 2026-12-21 | new | Skeleton of M0 |
