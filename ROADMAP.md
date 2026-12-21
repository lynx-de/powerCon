# powerCon: roadmap

> **Last reviewed:** 2026-12-21 · **Last updated:** 2026-12-21 · **Change:** minor (M4 done)

What is built in which order. What the app does and why is in `docs/concept.md`, decisions are in `docs/decisions.md`. A milestone is done when its "Done when" holds, `cargo xtask ci` is green and code and security review are through.

**Next:** M5

## M0: Repo skeleton

- [x] Cargo workspace with `model`, `store`, `engine`, `src-tauri`, `apps/powercon`, `apps/powercon-cli`, `xtask`
- [x] `frontend` with Vue, Vuetify, the rust-ui design system and `vue-i18n` (German, English)
- [x] `cargo xtask ci` with formatting, clippy, tests, layers, assets, CLI check and frontend checks
- [x] `CLAUDE.md`, `AGENTS.md`, `README.md`, `CHANGELOG.md`, `ATTRIBUTION.md`, `docs/architecture.md`

**Done when:** an empty window in our design opens in both languages and `powercon-cli --version` runs.

## M1: Circuits, meters and readings without a window

- [x] Model: circuit, meter (normal or HT/NT, register assignment), reading, replacement
- [x] Consumption across a replacement, also when the meter kind changes
- [x] Reading years: annual and interim readings, kWh per day, value converted to 365 days
- [x] SQLite storage with migrations
- [x] Commands and command line for creating, changing, deleting, replacing and reading
- [x] Refusal of values below the last one, warning for unusually high ones, check of later corrections

**Done when:** a circuit with a replaced meter gives the right consumption per reading year on the command line.

## M2: Window for recording

- [x] Frame of draft B: circuits on the left, chosen circuit on the right
- [x] Create, rename and delete circuits and meters
- [x] "Zähler wechseln…" with end and start readings
- [x] "Ablesen": all active meters on one page with the check while typing
- [x] Meter timeline and the "Ablesungen" tab with correcting and deleting; reading years as a plain table
- [x] Settings with the language; font, accent and light/dark from the system

**Done when:** everything from M1 can be done in the window, in German and English. From here the app is usable for recording.

## M3: Prices and evaluation

- [x] Price periods per circuit: normal or HT/NT, base price
- [x] Costs with a price change between two readings, spread over the days and marked as calculated; visible hint when a price is missing
- [x] "Verlauf": reading years in kWh and euro, split into HT, NT and normal, with the change from the previous year (not against an incomplete year, D10)
- [x] Figures: consumption, cost, average per day, NT share
- [x] "Alle Stromkreise": totals and distribution

**Done when:** the numbers of a worked example, calculated by hand, match the window and the command line.

## M4: Remote databases

- [x] PostgreSQL, MySQL and MariaDB with their migrations
- [x] Settings with "Verbindung prüfen", password in the system keychain, TLS
- [x] Clear messages when the server cannot be reached or the database belongs to a newer version
- [x] The storage tests from M1 against all four databases in containers

**Done when:** the same tests pass on SQLite, MySQL, MariaDB and PostgreSQL.

## M5: First release

- [ ] Icon, About window with version history, update in the app, single instance
- [ ] Packages for Linux (AppImage), macOS and Windows
- [ ] CI and release pipeline
- [ ] Trial on Linux with GNOME and KDE; on macOS and Windows the CI builds the packages and starts them in a smoke test

**Done when:** the app installs, starts and updates itself on Linux, and the CI builds, starts and updates the macOS and Windows packages.

**Needs the owner:** a decision on signing for Windows and macOS. The owner has no Mac or Windows computer, so nobody tries those by hand before the release.

## Later, not planned

Copying local data to a server, import and export, feed-in (2.8.0), reading meters automatically, forecasts.

## Progress log

| Date | What landed |
|---|---|
| 2026-12-21 | M4: PostgreSQL, MySQL and MariaDB with TLS and the password in the keychain, `cargo xtask databases` |
| 2026-12-21 | M3: price periods, cost per reading year, history chart, all circuits together |
| 2026-12-21 | M2: window for circuits, meters and readings, settings, look of the system |
| 2026-12-21 | M1: circuits, meters, readings and reading years on the command line, stored in SQLite |
| 2026-12-21 | M0: workspace, empty window in German and English, command line, `cargo xtask ci` |
| 2026-12-21 | Concept, layout and roadmap |

## Revision history

| Date | Kind | Change |
|---|---|---|
| 2026-12-21 | minor | M4 done; M5 without a manual trial on macOS and Windows |
| 2026-12-21 | minor | M3 done |
| 2026-12-21 | minor | M2 done |
| 2026-12-21 | minor | M1 done |
| 2026-12-21 | minor | Reading years instead of months (D7) |
| 2026-12-21 | minor | M0 done |
| 2026-12-21 | new | M0 to M5 |
