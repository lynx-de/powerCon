# powerCon — Backlog

**Last reviewed:** 2026-12-21

Status legend: **✅ Done** · **◐ In progress** · **☐ Open** · **⚠ Reopened** · **✖ Dropped**

Numbers are permanent. They are never renumbered or reused, and shipped entries stay.

## Overview

| # | Task | Scope | Status |
|---|---|---|---|
| 1 | **Gaps in the `cargo xtask` checks** | Ops | ☐ Open |
| 2 | **Panic guard of `Session::run` has no test** | Backend | ✅ Done |
| 3 | **Commands run one at a time** (`src-tauri/src/lib.rs`) | Backend | ☐ Open — confirm intent |
| 4 | **Missing `frontend/dist` gives a blank window without a message** | Backend | ☐ Open |
| 5 | **`powercon --version` prints nothing in a Windows release build** | Backend | ☐ Open |
| 6 | **CSP allows inline styles** | Frontend | ☐ Open — confirm intent |
| 7 | **Frontend rules nothing enforces** | Frontend | ☐ Open |
| 8 | **`npm audit` reports `minimatch` below `@vue/test-utils`** | Frontend | ☐ Open |
| 9 | **Reading years with a gap or only a few days mislead** (`crates/model/src/consumption.rs`) | Backend | ✅ Done |
| 10 | **Small findings from the reviews of M1** | Backend | ☐ Open |
| 11 | **Small findings from the reviews of M2** | Backend, Frontend | ☐ Open |
| 12 | **Texts of database errors may name connection data** (`Error::to_json`) | Backend | ☐ Open |
| 13 | **Small findings from the reviews and browser check of M3** | Frontend | ☐ Open |

---

<a id="1"></a>
## 1. Gaps in the `cargo xtask` checks — ☐ Open

**What happens.** The checks can pass although something is wrong:

- `assets` (`xtask/src/assets.rs`): folders named `dist`, `plan` or `target*` are skipped at any depth, not only in the repo root; a folder that cannot be read counts as clean; a path mentioned in running text of `ATTRIBUTION.md` counts as a row.
- `frontend` (`xtask/src/main.rs`): `npm ci` runs only when the lock file is newer than the installation, so a changed `package.json` without a new lock file goes unnoticed.
- `cli`: a relative `CARGO_TARGET_DIR` is resolved from the caller's folder, not from the repo root.
- `ci` does not pass `--locked` to cargo.
- `layers` (`xtask/src/layers.rs`): the GUI list lacks `tauri-utils`, `tauri-runtime`, `tauri-codegen`, `tauri-macros`, `gdk` and `webview2-com`; no test shows that `layers` and `assets` report a violation.
- Nothing checks that every crate root carries the `#![deny(clippy::unwrap_used, …)]` block, that `@tauri-apps/api` and the `tauri` crate match, or runs an advisory audit of cargo and npm packages.

**How it was found.** Code review of M0, by reading; not verified at runtime. The code comes from iRetroSync, which has the same gaps.

**Blocked on:** nothing

<a id="2"></a>
## 2. Panic guard of `Session::run` has no test — ✅ Done

**What happens.** `Session::run` (`crates/engine/src/lib.rs`) turns an escaped panic into `Error::Panic`, but no test proves it. The registry is static, so a test cannot add a panicking command.

**How it was found.** Code review of M0.

**Done** 2026-12-21: `a_panic_is_an_error_and_undoes_the_command` in `crates/engine/src/lib.rs`.

<a id="3"></a>
## 3. Commands run one at a time — ☐ Open — confirm intent

**What happens.** The shell keeps one `Mutex<Session>`, so a slow command, such as a query to a remote database, holds up every other one. Simple and safe for local data; look again with M4.

**How it was found.** Security review of M0, by reading.

**Blocked on:** nothing

<a id="4"></a>
## 4. Missing `frontend/dist` gives a blank window without a message — ☐ Open

**What happens.** `src-tauri/build.rs` creates an empty `frontend/dist` so that a fresh clone compiles, and ignores an error while doing so. `cargo run -p powercon` without `cargo xtask frontend` then opens a blank window.

**How it was found.** Code review of M0; not verified at runtime.

**Blocked on:** nothing

<a id="5"></a>
## 5. `powercon --version` prints nothing in a Windows release build — ☐ Open

**What happens.** `apps/powercon/src/main.rs` uses the `windows` subsystem in release builds, which has no console. `powercon-cli --version` works.

**How it was found.** Code review of M0; not verified on Windows.

**Blocked on:** nothing; decide with the packages in M5.

<a id="6"></a>
## 6. CSP allows inline styles — ☐ Open — confirm intent

**What happens.** `style-src` in `src-tauri/tauri.conf.json` holds `'unsafe-inline'`, taken over from iRetroSync for Vuetify's theme styles. Injected markup could restyle the window; `v-html` is forbidden by ESLint.

**How it was found.** Security review of M0.

**Blocked on:** nothing

<a id="7"></a>
## 7. Frontend rules nothing enforces — ☐ Open

**What happens.**

- No lint rule finds UI texts written into a component instead of `frontend/src/locales`.
- The README asks for Node.js 22, but `frontend/package.json` has no `engines` field.

**How it was found.** Code review of M0.

**Blocked on:** nothing

<a id="8"></a>
## 8. `npm audit` reports `minimatch` below `@vue/test-utils` — ☐ Open

**What happens.** Five moderate reports (GHSA-g3hv-75wg-m249, GHSA-c859-jr93-m5j4), all through packages used only by the tests; the built app does not contain them. The offered fix goes back to `@vue/test-utils` 2.4.

**How it was found.** `npm audit` on 2026-12-21.

**Blocked on:** a newer `@vue/test-utils`

<a id="9"></a>
## 9. Reading years with a gap or only a few days mislead — ✅ Done

**What happens.** Two cases in `reading_years` that `docs/concept.md` does not cover:

- A circuit may have days without a meter, for example when the old one was removed in March and the new one installed in June. These days count for kWh per day and the value converted to 365 days, so both are too low, without a hint.
- A circuit that starts on 28 December and is read on 2 January gets a reading year of five days, converted to 365 days.

**How it was found.** Code and security review of M1, by reading.

**Done** 2026-12-21: such years are incomplete and have no value for 365 days (D10); kWh per day counts only days with a meter.

<a id="10"></a>
## 10. Small findings from the reviews of M1 — ☐ Open

**What happens.**

- Read-only commands (`circuit.list`, `circuit.show`, `consumption.*`, and `reading.check`, which runs while a value is typed) take the write lock too (`Store::begin`), so they wait up to five seconds for another powerCon that is writing, then fail.
- `Split::total` and the sums in `crates/model/src/consumption.rs` are plain `i64` additions. An overflow needs millions of meters in one circuit.
- `circuit.show` shows stored data without `model::check`; in a database changed by hand, only the next change or evaluation reports the error.
- Circuit names and meter numbers may occur twice. For meters that is wanted (roll-over), for circuits nobody decided it.
- No cap on the number of circuits, meters and readings; `Tx::meters` runs one query per meter. Look again with M4.
- The database file gets the default permissions, so other local users may be able to read it; `trusted_schema` is left on.
- The command line takes its params as arguments, which other local users can see in the process list. Matters once a command takes a secret (M4).
- `reading.change` warns about the consumption up to the changed reading, not about the one after it.
- Several readings on one day count as one day each in the average of the warning.
- `hostile_params_never_panic` runs all commands on one database, so later calls meet fewer records.
- The error for a bad name does not say whether the circuit or the meter number is meant.

**How it was found.** Code and security review of M1, by reading.

**Blocked on:** nothing

<a id="11"></a>
## 11. Small findings from the reviews of M2 — ☐ Open

**What happens.**

- `Settings::save` (`crates/engine/src/settings.rs`) always uses `config.json.new` and follows a link of that name. When the window and the command line change settings at the same moment, one change can get lost.
- A `config.json` above 64 KiB is reported as "EOF while parsing" instead of too large. It is not overwritten.
- The look of the system was tried on Linux only. The Windows part of `src-tauri/src/appearance.rs` compiles, the macOS part could not be compiled on Linux.
- `gsettings` is found through `PATH` (`src-tauri/src/appearance.rs`).
- A broken `config.json` is reported only on the settings page, and the window offers no way to replace it.
- The date picker covers the action button of the dialog behind it.
- `frontend/src/mock.ts` ignores `confirm` and does not trim meter numbers, unlike the core.
- `since_last` and `entries` are tested with an HT/NT meter only in one case each.
- Ghost buttons get a frame from the `VBtn` default of the design system; `frontend/src/App.vue` takes it away, and the second focus frame inside text fields and the cut-off one in the drawer too. It also sets the text size of the items there. All of it belongs in the `rust-ui` skill.

**How it was found.** Code and security review of M2, by reading.

**Blocked on:** nothing

<a id="12"></a>
## 12. Texts of database errors may name connection data — ☐ Open

**What happens.** `Error::to_json` gives the window the English message of `powercon_store::Error`. With a remote database (M4) it may hold host, user or more. Check before M4 that no password can get there.

**How it was found.** Code review of M2, by reading.

**Blocked on:** M4

<a id="13"></a>
## 13. Small findings from the reviews and browser check of M3 — ☐ Open

**What happens.**

- At 800 px width the price and year tables scroll sideways; the action menu of a price period is off screen until then.
- Row menus expose their entries as list items, not menu items, and the browser reports form fields without a label.
- `price.list` sits outside the per-circuit `try` of `frontend/src/store.ts`: one unreadable price row fails the whole window load.
- `consumption.all` fails without naming the circuit whose data does not pass the check.
- "Alle Stromkreise" compares a year with the entry before it; with merged periods such as "2024–2025" a change can be missing.
- `frontend/src/mock.ts` never gives `change` or `calculated`, so no UI test covers them.

**How it was found.** Code and security review and browser check of M3.

**Blocked on:** nothing
