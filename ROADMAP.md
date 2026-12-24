# powerCon: roadmap

> **Last reviewed:** 2026-12-21 · **Last updated:** 2026-12-24 · **Change:** minor (M6 postponed)

What is built in which order. What the app does and why is in `docs/concept.md`, decisions are in `docs/decisions.md`. A milestone is done when its "Done when" holds, `cargo xtask ci` is green and code and security review are through.

**Next:** open entries of `docs/TODO.md`; no milestone is planned. M6 is postponed.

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

## M5: First release for Linux

- [x] Icon, single instance
- [x] Version entry in the menu and dialog with the release notes, also the About window (D26)
- [x] Package for Linux (AppImage)
- [x] CI and release pipeline: a tag becomes a GitHub release with the files named and signed as in `docs/updater.md` (D27); `.github/workflows/ci.yml`, first release 26.52.02
- [x] Update in the app (concept: `docs/updater.md`), after packages and pipeline:
  - [x] `crates/update`: check, download with checksum and signature check, swap of the program file
  - [x] Commands to search, install and ask for the progress
  - [x] Version entry and dialog: search at the start and on request with animation, "Install update …", progress bar, notice to restart
  - [x] Trial from one real release to the next (26.52.02 → 26.52.03)
  - [x] Into the `rust-release` and `rust-ui` skills, for our other apps with a public repository (D25)
- [x] Trial on Linux with GNOME and KDE

**Done when:** the app installs, starts and updates itself on Linux.

**Needs the owner:** the key pair for the updates (made by the owner, private key as a secret in GitHub and as a backup).

## Later, not planned

Copying data from a server back to the computer, sync, import and export, feed-in (2.8.0), reading meters automatically, forecasts.

## M6: Windows and macOS (postponed)

**Postponed (2026-12-24, by the owner):** not needed at the moment. It comes after everything else.

- [ ] Packages for Windows and macOS, built and signed for the update by the release pipeline
- [ ] Update in the app on both
- [ ] The CI starts the packages in a smoke test and updates them from one version to the next
- [ ] Guide for the first start, as long as the packages are not signed for the system

**Done when:** the CI builds, starts and updates the packages for both systems.

**Needs the owner:** a decision on signing for the systems (Windows Authenticode, Apple Developer ID). The owner has no Mac or Windows computer, so nobody tries the packages by hand before the release.

**Postponed (2026-12-22, no access to Windows or macOS):** the manual checks of `docs/TODO.md` #5 (`--version` on Windows), #11 (look of the system) and #14 (keychain).

## Progress log

| Date | What landed |
|---|---|
| 2026-12-24 | Local data can be copied to an empty server when changing the storage (D30) |
| 2026-12-23 | M5 done: the updater is in the `rust-release` and `rust-ui` skills |
| 2026-12-23 | M5: update from 26.52.02 to 26.52.03 tried on Linux |
| 2026-12-23 | M5: first release from the pipeline, 26.52.02 |
| 2026-12-23 | M5: update commands, menu entry and dialog with search, progress and restart notice |
| 2026-12-22 | M5: `crates/update`, search, checked download and swap of the program file |
| 2026-12-22 | M5: version entry in the menu and dialog with the release notes |
| 2026-12-21 | M4: PostgreSQL, MySQL and MariaDB with TLS and the password in the keychain, `cargo xtask databases` |
| 2026-12-21 | M3: price periods, cost per reading year, history chart, all circuits together |
| 2026-12-21 | M2: window for circuits, meters and readings, settings, look of the system |
| 2026-12-21 | M1: circuits, meters, readings and reading years on the command line, stored in SQLite |
| 2026-12-21 | M0: workspace, empty window in German and English, command line, `cargo xtask ci` |
| 2026-12-21 | Concept, layout and roadmap |

## Revision history

| Date | Kind | Change |
|---|---|---|
| 2026-12-24 | minor | M6 (Windows and macOS) postponed, moved behind everything else |
| 2026-12-24 | minor | Copying local data to a server done, outside the milestones |
| 2026-12-23 | minor | M5 done |
| 2026-12-23 | minor | M5: update tried from release to release |
| 2026-12-23 | minor | M5: release pipeline done with 26.52.02 |
| 2026-12-23 | minor | M5: update in the window done |
| 2026-12-22 | minor | M5: `crates/update` done |
| 2026-12-22 | minor | M5: release pipeline written, not yet run |
| 2026-12-22 | minor | M5: version entry and release notes done |
| 2026-12-22 | minor | Packages for Windows and macOS moved from M5 to the new M6 |
| 2026-12-22 | minor | M5: update in the app split into steps, concept in `docs/updater.md` |
| 2026-12-22 | patch | Manual checks on Windows and macOS postponed |
| 2026-12-21 | minor | M4 done; M5 without a manual trial on macOS and Windows |
| 2026-12-21 | minor | M3 done |
| 2026-12-21 | minor | M2 done |
| 2026-12-21 | minor | M1 done |
| 2026-12-21 | minor | Reading years instead of months (D7) |
| 2026-12-21 | minor | M0 done |
| 2026-12-21 | new | M0 to M5 |
