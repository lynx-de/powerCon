# powerCon: decisions

> **Last reviewed:** 2026-12-21 · **Last updated:** 2026-12-27 · **Change:** minor (D18)

## D1 — Layout: circuit first (owner, 2026-12-21)

Draft B of `design/entwuerfe.html`: circuits on the left, everything about one circuit on the right. It matches the data: a circuit with several meters over time.

## D2 — German and English from the start (owner, 2026-12-21)

More languages only add a catalog.

## D3 — Bundled SQLite (owner, 2026-12-21)

Exception to "no C bindings", as in iRetroSync D9.

## D4 — Prices belong to the circuit (owner, 2026-12-21)

Every circuit has its own price periods. No shared tariffs that are assigned to circuits.

## D5 — No chart library (2026-12-21)

The charts are stacked bars and simple lines. Own components follow the design tokens without a dependency.

## D6 — sqlx for all databases, with tokio inside the storage crate (owner, 2026-12-21)

The `rust-app` conventions say "no tokio in the apps". `sqlx` needs an async runtime, but covers SQLite, MySQL, MariaDB and PostgreSQL with one API. The runtime stays private to `crates/store`; everything above it is synchronous. The alternative is one separate driver per database and three times the query code.

## D7 — Evaluation per reading year, not per month (2026-12-21)

The owner reads the meters once a year, between the beginning and the end of December, with few exceptions. Monthly figures would be made up. A year therefore runs from one annual reading to the next, so its consumption is measured. Calendar years were the alternative; they would estimate up to a month at each end. The rule for the annual reading is in `concept.md`, "Terms"; nothing has to be marked by hand.

## D8 — "Unusually high" is more than three times the average before (2026-12-21)

A new or corrected reading, and the end reading of a replaced meter, is compared per day with everything the circuit used before it, across its meters. When that is not high, the consumption from there to the next reading is compared too: a value too low shows only there. The warning needs at least 30 days to compare with. It never refuses a value. The threshold is a guess that should catch a digit too many without warning about a cold winter.

## D9 — Two readings equally close to 31 December: the earlier one counts (2026-12-21)

30 December and 1 January are both one day away. The earlier one lies in the year it closes.

## D10 — Incomplete reading years are not converted or compared (owner, 2026-12-21)

A circuit recorded from November on has a first reading year of two winter months. Converted to 365 days, a heat pump would show far too much, and the next year would look like a big saving. The measured consumption stays visible. The rule is in `concept.md`, "How values are calculated".

## D11 — The window translates errors, the core names them (2026-12-21)

`Error::to_json` gives the window a code, the values that belong to it and the English message. The texts are in the catalogs below `errors`; a test in the engine checks that every code has one in every language. The command line keeps the English message. Translating in Rust would need a second set of catalogs.

## D12 — Settings are a config file of the core (2026-12-21)

`config.json` holds language, accent and light/dark, so the command line can change them too, and M4 adds the storage there. A file that cannot be read is an error and is never overwritten; `settings.reset` keeps it under another name and writes the defaults with its file mode. A change reads and replaces the file under a lock on `config.lock`, so of two powerCons neither loses the other's change. Accent and light/dark count only where the system names none.

## D13 — A single price covers HT and NT, HT/NT prices cover no normal consumption (2026-12-21)

The kind of a meter can change at a replacement, the price periods do not have to follow. One price is a real tariff for a two-register meter. A normal meter under HT and NT prices has no price; guessing which of the two applies would be made up.

## D14 — The base price counts every day of a reading year (2026-12-21)

Also days without a meter: the contract runs on. It is stored in millionths of a euro per month.

## D15 — A partly missing price shows the cost of the rest, marked (2026-12-21)

With no priced day at all there is no figure, only "price missing". With some, the sum of the priced part is shown with "price partly missing", and no change of cost against the year before.

## D16 — "Alle Stromkreise" groups by the whole name of a year (2026-12-21)

A period "2024–2025" of one circuit is not added to the year 2025 of another. A change against the year before is shown only when both hold the same circuits and every one is complete; the year before is the period that ends the year before, also when a merged period stands between them in the list.

## D17 — Deleting a circuit with price periods asks first (2026-12-21)

Also a circuit without meters: its price periods are typed in by hand and would be gone.

## D18 — TLS through rustls with aws-lc-rs (owner, 2026-12-21, changed 2026-12-27)

The second exception to "no C code" after D3: `aws-lc-rs` holds C and assembly. It is the default of rustls and has post-quantum key exchange. Until 2026-12-27 it was `ring`, which has none and which rustls deprecates for that. The alternative, the TLS of the system, means OpenSSL on Linux and one more library the AppImage depends on. The certificates come from the system's store, so a CA of the own network counts once the system trusts it.

## D19 — On a server every command that changes data locks the same rows (2026-12-21)

SQLite locks the whole file with `BEGIN IMMEDIATE`. A server has no such lock, so each transaction that writes starts with `SELECT … FROM _sqlx_migrations FOR UPDATE`; the rows are always there and every powerCon locks them first. What a command read and checked is then still true when it writes, as with SQLite. Commands that only read take no lock, on a server and with SQLite; their transaction sees one state of the data (`REPEATABLE READ` on a server). A waiting command gives up after five seconds with "another powerCon is saving".

## D20 — The password lives in the keychain, per server, user and database (2026-12-21)

A changed host never gets the password of another one, and a connection that is not checked or not encrypted (D21) never gets the one of a checked connection: it has to be typed again. `config.json` holds the rest. The command line takes params with a password on standard input (`run storage.change -`), because arguments are visible to every user of the computer. A password stays in the keychain when `storage.change` leaves its server, so going back needs no typing; only when the settings cannot be saved is the password just entered taken back (owner, 2026-12-22).

## D21 — Three settings for TLS, checked by default (owner, 2026-12-21)

`tls` of a server is `verify` by default: TLS with a valid certificate for the host name. `unchecked` takes any certificate, since MySQL and MariaDB make their own that nothing trusts: someone who only listens sees nothing, someone who steps in between can. `off` uses no TLS, for a server in the own network that offers none, such as a plain PostgreSQL container; then everyone in the network can read password and data. The window warns for both. None of them falls back to a weaker one by itself. Without TLS, MySQL 8 sends the password encrypted with the server's RSA key (`mysql-rsa`), which protects only against listening.

## D22 — Changing the storage copies nothing (2026-12-21)

Except from the local file to an empty server (D30). The new database must be reachable and not newer than the app before anything changes. The tables are created on the first use, so the database must exist and the user may create tables; `storage.check` finds out without creating anything, though not whether every right the tables need is there (foreign keys on MySQL). The database is for powerCon alone: one with the `_sqlx_migrations` of another program is refused. MySQL and MariaDB cannot undo half a migration; such a database is refused with its own message and has to be emptied by hand, because tables in it may belong to somebody else. The storage tests against the servers run with `cargo xtask databases` in Docker containers, not in `cargo xtask ci`, which needs no Docker.

## D23 — Only commands that need the data wait for each other (owner, 2026-12-21)

One lock around the whole `Session` let a slow server hold up the settings too. Now `Session` locks the open database and `config.json` separately, so settings, `storage.check` and connecting to a new database go on while a command waits for its server. Commands on the data still run one after the other: `Store` has one connection, and every transaction that writes takes the lock of the whole database anyway (D19), so more connections would mostly wait there. `storage.check` and `storage.change` run one after the other, so of two changes the later one counts. What is entered while a new database is still connecting goes to the old one, and the window says so; only readings are saved afterwards, and the storage cannot be changed while they are being saved. `storage.change` waits for the command that is using the old database; commands that waited behind it are refused, because their ids belong to the old database.

## D24 — No two circuits have the same name (owner, 2026-12-22)

`circuit.create` and `circuit.rename` refuse a name that another circuit has, compared exactly after trimming. The core checks it in the writing transaction and there is no UNIQUE index: a database from before may hold two circuits of one name, which must keep working, so renaming a circuit to the name it already has stays allowed.

## D25 — Update in the app from GitHub Releases, only with a public repository (owner, 2026-12-22)

The updater of the `rust-release` skill, with GitHub releases as its source instead of an own server, checked by a SHA-256 checksum against damaged downloads and by a signature (D27). An app with a private repository does not get it by default but a solution of its own: its releases need a token, and a token in the app is no secret. The Tauri updater is built around Tauri's own bundles and installers, and its install step closes the app on Windows, while the owner wants the notice to restart after the update. Details are in `updater.md`.

## D26 — The version entry in the menu is the place for release notes and updates (owner, 2026-12-22)

It shows the installed version, the running search and an update that was found, and opens the dialog with the release notes, the search and the progress. The dialog is also the About window.

## D27 — Updates are signed, the key is a secret in GitHub (owner, 2026-12-22)

The release pipeline signs with `minisign`, the app holds the public key. This does not help when somebody takes over the GitHub account; the owner relies on two-factor login there. A key only on the owner's computer was the safer alternative, but needs a step by hand for every release. Signing for Windows and macOS is decided when those packages are built.

## D28 — One window per data folder, by a lock file (2026-12-22)

The window holds `window.lock` in the data folder; a second start writes its activation token into `raise` there, which the window reads four times a second, and leaves. `tauri-plugin-single-instance` goes by the app's identifier by default, so a run on scratch data would reach the user's real window, and on Linux it hands the first instance only arguments and working folder, not the token. On Wayland the running window uses that token to come forward, so what was typed in it stays.

## D29 — The AppImage uses the system's WebKitGTK (2026-12-22)

The image holds only the program; WebKitGTK 4.1 and GTK 3 come from the system, as in iRetroSync. Bundling them would make the image many times larger and leave their security updates to us. A system without `webkit2gtk-4.1` cannot start it, and a release must be built on a system no newer than the oldest one it should run on.

## D30 — The local data moves to an empty server, once and in one direction (owner, 2026-12-24)

Who starts locally and moves to a server later should not type everything in again. `storage.change` asks when the local file in use holds circuits and the database on the server holds none; `local` answers `copy` or `leave`. The copy is one transaction on the server and goes only into an empty database, so nothing is merged or overwritten. The local file is locked until the settings name the server, and stays as it was. When the connection ends just as the copy is saved, or the settings cannot be saved, the copy may be on the server while the app still uses the file; the next change to that server finds data there and uses it without copying. Entries made locally in between are then missing on the server. A second powerCon that is running on the local file writes nothing more to it once the settings name the server (D31).

A sync in both directions was designed first and dropped by the owner as too much: it needs the last common state, rules for conflicts and a dialog for them.

## D31 — A storage changed by another powerCon is noticed at the next command (2026-12-24)

Every command on the data compares the server of its open database with `config.json`, once its transaction has begun: a copy to a server (D30) holds the lock of the local file until the settings are saved, so a command that waited for it sees the new settings. When they differ, every command is refused, not only the first, because others with ids of the old database may be on their way; `storage.reopen` ends that. The window calls it by itself, drops what was typed for the old storage, reads the new one and says so. It does not watch the file: until its next command an idle window shows the old data. A `config.json` that cannot be read does not count as a change. For a change without a copy no lock is held: a command that has just looked still saves to the old storage, as if it had come before the change.

## Revision history

| Date | Kind | Change |
|---|---|---|
| 2026-12-27 | minor | D18: `aws-lc-rs` instead of `ring` |
| 2026-12-24 | minor | D31: a storage changed by another powerCon; D30 adjusted |
| 2026-12-24 | minor | D30: local data moves to an empty server; D22 adjusted |
| 2026-12-22 | minor | D29: AppImage with the system's WebKitGTK |
| 2026-12-22 | minor | D28: one window per data folder |
| 2026-12-22 | minor | D25: update from GitHub Releases; D26: version entry in the menu; D27: signed updates |
| 2026-12-22 | minor | D20: the password of a server no longer used stays; D24: circuit names are unique |
| 2026-12-22 | minor | D23: no readings saved during a change of storage, no change while saving |
| 2026-12-22 | minor | D20: per kind of connection; D22: rights, databases of other programs; D23: waiting commands are refused |
| 2026-12-21 | minor | D8: also the consumption after a reading; D19: reading takes no lock |
| 2026-12-21 | minor | D23 |
| 2026-12-21 | minor | D18 to D22 |
| 2026-12-21 | minor | D13 to D17 |
| 2026-12-21 | minor | D11, D12 |
| 2026-12-21 | minor | D10 |
| 2026-12-21 | minor | D8, D9 |
| 2026-12-21 | minor | D7 |
| 2026-12-21 | new | D1 to D6 |
