# powerCon — Backlog

**Last reviewed:** 2026-12-21

Status legend: **✅ Done** · **◐ In progress** · **☐ Open** · **⚠ Reopened** · **✖ Dropped**

Numbers are permanent. They are never renumbered or reused, and shipped entries stay.

## Overview

| # | Task | Scope | Status |
|---|---|---|---|
| 1 | **Gaps in the `cargo xtask` checks** | Ops | ✅ Done 2026-12-21 |
| 2 | **Panic guard of `Session::run` has no test** | Backend | ✅ Done |
| 3 | **Commands run one at a time** (`src-tauri/src/lib.rs`) | Backend | ✅ Done |
| 4 | **Missing `frontend/dist` gives a blank window without a message** | Backend | ✅ Done 2026-12-21 |
| 5 | **`powercon --version` prints nothing in a Windows release build** | Backend | ☐ Open |
| 6 | **CSP allows inline styles** | Frontend | ✖ Dropped |
| 7 | **Frontend rules nothing enforces** | Frontend | ✅ Done 2026-12-21 |
| 8 | **`npm audit` reports `minimatch` below `@vue/test-utils`** | Frontend | ☐ Open |
| 9 | **Reading years with a gap or only a few days mislead** (`crates/model/src/consumption.rs`) | Backend | ✅ Done |
| 10 | **Small findings from the reviews of M1** | Backend | ✅ Done 2026-12-22 |
| 11 | **Small findings from the reviews of M2** | Backend, Frontend | ◐ In progress — macOS/Windows look, `rust-ui` defaults |
| 12 | **Texts of database errors may name connection data** (`Error::to_json`) | Backend | ✅ Done |
| 13 | **Small findings from the reviews and browser check of M3** | Frontend | ✅ Done 2026-12-21 |
| 14 | **Small findings from the reviews and browser check of M4** | Backend, Frontend, Ops | ◐ In progress — keychain on KWallet, macOS and Windows |
| 15 | **One circuit that cannot be read keeps the whole window from loading** (`frontend/src/store.ts`) | Frontend, Backend | ✅ Done 2026-12-24 |
| 16 | **`powercon` panics when there is no display** (`run_app`) | Backend | ☐ Open |
| 17 | **Migration checksums may depend on the line endings of the checkout** | Ops | ☐ Open |
| 18 | **Small findings from working through entries 1 to 14** | Backend, Frontend, Ops | ☐ Open |
| 19 | **The release builds on `ubuntu-22.04`, which GitHub retires in April 2027** (`.github/workflows/ci.yml`) | Ops | ☐ Open |
| 20 | **The release workflow's "tag is on main" check stops only mistakes** (`.github/workflows/ci.yml`) | Ops | ☐ Open |
| 21 | **Small findings from the reviews of `crates/update`** | Backend | ☐ Open |
| 22 | **`rust-release` skill still describes egui apps** (optimized-workflow plugin) | Ops | ☐ Open |
| 23 | **A running powerCon keeps its storage when another one changes it** | Backend | ✅ Done 2026-12-24 |
| 24 | **More than 1000 circuits keep the window from loading** (`circuit.list`) | Frontend, Backend | ☐ Open |

---

<a id="1"></a>
## 1. Gaps in the `cargo xtask` checks — ✅ Done 2026-12-21

`assets` skips build output only where it belongs, fails on an unreadable folder and counts only table rows; `frontend` installs again after a changed `package.json`; `ci` runs with `--locked`, checks the deny blocks and the Tauri versions, and `layers` knows more GUI crates. `cargo xtask audit` checks advisories outside `ci`, see [architecture](architecture.md). What was it: the checks could pass although something was wrong.

<a id="2"></a>
## 2. Panic guard of `Session::run` has no test — ✅ Done

**What happens.** `Session::run` (`crates/engine/src/lib.rs`) turns an escaped panic into `Error::Panic`, but no test proves it. The registry is static, so a test cannot add a panicking command.

**How it was found.** Code review of M0.

**Done** 2026-12-21: `a_panic_is_an_error_and_undoes_the_command` in `crates/engine/src/lib.rs`.

<a id="3"></a>
## 3. Commands run one at a time — ✅ Done

**What happens.** The shell keeps one `Mutex<Session>`, so a slow command, such as a query to a remote database, holds up every other one. Simple and safe for local data. Since M4 a server has ten seconds per step, so an unreachable one holds up the window for up to ten seconds; after a failed attempt to connect again, commands fail at once for ten seconds.

**How it was found.** Security review of M0, by reading.

**Done** 2026-12-21: only commands that need the data wait for each other (D23); `a_slow_database_holds_up_only_what_needs_it` in `crates/engine/src/lib.rs`.

<a id="4"></a>
## 4. Missing `frontend/dist` gives a blank window without a message — ✅ Done 2026-12-21

A window built without the frontend does not open: it exits with a message that names `cargo xtask frontend`, see [architecture](architecture.md). What was it: `src-tauri/build.rs` creates an empty `frontend/dist`, and the window stayed blank.

<a id="5"></a>
## 5. `powercon --version` prints nothing in a Windows release build — ☐ Open

**What happens.** `apps/powercon/src/main.rs` uses the `windows` subsystem in release builds, which has no console. `powercon-cli --version` works. The message of entry 4 about a missing frontend is not seen there either.

**How it was found.** Code review of M0; not verified on Windows.

**Blocked on:** no access to Windows (postponed 2026-12-22); decide with the packages in M6.

<a id="6"></a>
## 6. CSP allows inline styles — ✖ Dropped

**What happens.** `style-src` in `src-tauri/tauri.conf.json` holds `'unsafe-inline'`, taken over from iRetroSync for Vuetify's theme styles. Injected markup could restyle the window; `v-html` is forbidden by ESLint.

**How it was found.** Security review of M0.

**Dropped** 2026-12-21 (owner): no security problem. Scripts are limited to the app's own files, `v-html` is forbidden, and the CSP lets styles load nothing from outside.

<a id="7"></a>
## 7. Frontend rules nothing enforces — ✅ Done 2026-12-21

ESLint (`vue/no-bare-strings-in-template`, `frontend/eslint.config.js`) rejects UI texts written into a component template, and `frontend/package.json` names the Node.js versions it needs. Texts built in `<script>` are not checked. What was it: neither rule was enforced.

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
## 10. Small findings from the reviews of M1 — ✅ Done 2026-12-22

No two circuits can be given the same name (D24 in [decisions.md](decisions.md), owner); meter numbers may occur twice (roll-over). The other points were done on 2026-12-21, see [Data](architecture.md#data). Was it: small findings from the code and security review of M1.

<a id="11"></a>
## 11. Small findings from the reviews of M2 — ◐ In progress

Done on 2026-12-21: settings changes are locked against each other and no longer follow a link, a too large or broken `config.json` is named and can be replaced (`settings.reset`), `gsettings` has a fixed path, the date picker opens beside the field, the mock follows the core, and HT/NT meters have more tests.

**What is left.**

- The look of the system was tried on Linux only. The Windows part of `src-tauri/src/appearance.rs` compiles, the macOS part could not be compiled on Linux. Needs both systems.
- Ghost buttons get a frame from the `VBtn` default of the design system; `frontend/src/App.vue` takes it away, and the second focus frame inside text fields and the cut-off one in the drawer too. It also sets the text size of the items there. All of it belongs in the `rust-ui` skill.

**Blocked on:** the look on Windows and macOS: no access to either (postponed 2026-12-22). The rest is not blocked.

<a id="12"></a>
## 12. Texts of database errors may name connection data — ✅ Done

**What happens.** `Error::to_json` gives the window the English message of `powercon_store::Error`. With a remote database (M4) it may hold host, user or more. Check before M4 that no password can get there.

**How it was found.** Code review of M2, by reading.

**Done** 2026-12-21: connections are built from fields, never from a URL, and nothing prints the connect options. A server's text may name host and user, never the password; `a_server_that_is_not_there_or_not_named` and `a_server_that_fails_changes_nothing` check it, and the container tests check it for a refused login.

<a id="13"></a>
## 13. Small findings from the reviews and browser check of M3 — ✅ Done 2026-12-21

The row menu of a price period stays in sight in a narrow window (the tables themselves still scroll sideways), row menus are menus with menu items, a price that cannot be read no longer fails the window load, `consumption.all` names the circuit that fails, "Alle Stromkreise" compares with the period that ends the year before ([D16](decisions.md)), and the mock gives `change` and `calculated`. No change for the "form field without a label" report: every input has a label; the browser means the second, `aria-hidden` label that Vuetify's fields draw, and the caption of the radio group, which the group names through `aria-labelledby`.

<a id="14"></a>
## 14. Small findings from the reviews and browser check of M4 — ◐ In progress

**What is left.** The keychain was not tried with KWallet, macOS or Windows. The owner can try KWallet on the KDE desktop; macOS and Windows need other computers.

**Done** 2026-12-22, see [Data](architecture.md#data) and D20, D22, D23 in [decisions.md](decisions.md):

- `storage.check` finds out whether the user may create tables. A missing right, tables created only half, the database of another program and a `COMMIT` without an answer have their own messages; after the last one the window reads the data again.
- A stored password counts only for the kind of connection it was entered for and for a host name in any case, stays in the keychain when `storage.change` leaves its server (owner), and the previous one is put back when the settings cannot be saved. `PGPASSWORD` is never sent.
- A command that waited while the storage changed is refused, and the window says where entries go while a new one connects; after the switch it drops the old data at once.
- A query gives at most 200,000 rows, `run <id> -` refuses more than 1 MiB, and `cargo xtask databases` has a random password and keeps the key off the disk.
- With GNOME Keyring in a container, keeping, using and removing a password works; without a session bus or a secret service the message says so.

**No change, on purpose.** An unreadable `config.json` can be replaced since entry 11. MySQL and MariaDB cannot undo half a migration, and emptying the database is left to the user. `sqlx` offers no way to unset the other `PG…` variables or to limit a single row. An I/O error of kind `InvalidData` on a connection comes only from TLS. `storage.change` waits for the command that uses the old database. The design system has no green, so success and information share a colour; for the fields without a label see entry 13.

**How it was found.** Code and security review and browser check of M4, and the reviews of entry 3.

**Blocked on:** a manual trial by the owner: KWallet can be tried now; macOS and Windows are postponed (no access, 2026-12-22)

<a id="15"></a>
## 15. One circuit that cannot be read keeps the whole window from loading — ✅ Done 2026-12-24

The error stays with the circuit: the others load, and the circuit can be deleted without its meters being read (`circuit()` in `frontend/src/store.ts`, `circuit.delete`). What was it: `circuit.show` stood outside the `try`, and `circuit.delete` read the meters even when confirmed. More than 1000 circuits is entry 24.

<a id="16"></a>
## 16. `powercon` panics when there is no display — ☐ Open

**What happens.** Without a display, `run_app` (`src-tauri/src/lib.rs`) ends with a panic inside `tao`/GTK and exit code 101 instead of a message. It breaks the rule "never crash", though the panic is not in our code.

**How it was found.** Seen at runtime while fixing the review findings of entry 4.

**Blocked on:** nothing

<a id="17"></a>
## 17. Migration checksums may depend on the line endings of the checkout — ☐ Open

**What happens.** The repo has no `.gitattributes`. A Windows checkout with `autocrlf` may give the files in `crates/store/migrations` other checksums, so a Windows build could take a database created on Linux for the one of another program.

**How it was found.** Code review of entries 1 to 14, by reading; how `sqlx` treats line endings was not checked.

**Blocked on:** nothing; settle it before the Windows package in M6.

<a id="18"></a>
## 18. Small findings from working through entries 1 to 14 — ☐ Open

**What happens.**

- `errorText` (`frontend/src/format.ts`) formats every `max` as kWh, so the text for too many price periods (`price_count`) names an energy instead of a number.
- After a dialog opened from a row menu closes, the focus is on `BODY` instead of the menu button (`CircuitPage.vue`, `PricesPage.vue`; seen in the browser).
- A `config.json` that breaks while the window is open is reported only on the settings page; the button to replace it comes after a restart (`changeSettings` in `frontend/src/store.ts`).
- `Settings` replaces `config.json` with a file of default permissions, so a stricter mode set by the user is lost. The file holds host and user, never the password.
- `cargo xtask databases` writes its certificate to `target/` in the repo and ignores `CARGO_TARGET_DIR`; without that folder it may fail.
- The isolation level for reads on MySQL and MariaDB has no test against a server set to `READ-COMMITTED`.

**How it was found.** Work on and reviews of entries 1 to 14; where nothing else is said, by reading.

**Blocked on:** nothing

<a id="19"></a>
## 19. The release builds on `ubuntu-22.04`, which GitHub retires in April 2027 — ☐ Open

**What happens.** The runner label is deprecated since 2026-09-17, has announced brownouts and is removed on 2027-04-17 (actions/runner-images #14254). Both the check and the release build use it, because the AppImage must be built on the oldest system it should run on (D29). Building in an `ubuntu:22.04` container, or moving to 24.04 and dropping older systems, would replace it.

**How it was found.** Work on the release pipeline, web search.

**Blocked on:** nothing

<a id="20"></a>
## 20. The release workflow's "tag is on main" check stops only mistakes — ☐ Open

**What happens.** The check is part of the workflow of the tagged commit, and `main` is not protected. Somebody with an admin token, such as a local tool that uses it, can tag any commit with a changed workflow and get it signed. D27 accepts a taken-over account; protecting `main` would not close this either.

**How it was found.** Security review of the release pipeline.

**Blocked on:** nothing

<a id="21"></a>
## 21. Small findings from the reviews of `crates/update` — ☐ Open

**What happens.**

- A stalled download cannot be cancelled and hangs until the limit of ten minutes; a slow line that needs longer for the whole file fails.
- `rustls` deprecates its ring provider (no post-quantum key exchange); `crates/update` allows the warning because of D18.
- `cleanup` removes every `<program>.new<pid>`, also the one another running window is still writing; that install then fails and the old program stays.
- Before M6: on Windows and macOS `target()` names the running program, so `powercon-cli run app.installUpdate` would put the window program in its place. Only the AppImage check keeps the command line out today.

**How it was found.** Code and security review of `crates/update`, by reading; the deprecation by clippy.

**Blocked on:** nothing

<a id="22"></a>
## 22. `rust-release` skill still describes egui apps — ☐ Open

**What happens.** The updater, version entry and About dialog of the skill are now the Tauri ones, but `raise.rs`, `browser.rs`, "Report a problem" and parts of the restart and tray text are still egui code, although `rust-ui` decides for Tauri.

**How it was found.** Moving the updater into the skill.

**Blocked on:** nothing

<a id="23"></a>
## 23. A running powerCon keeps its storage when another one changes it — ✅ Done 2026-12-24

Commands on the data are refused until `storage.reopen`, and the window follows by itself (D31). What was it: `Session` opened the database once and went on writing to the old one.

<a id="24"></a>
## 24. More than 1000 circuits keep the window from loading — ☐ Open

**What happens.** When a change from outside left more than 1000 circuits, `circuit.list` fails with `count`. The window then shows none, so none can be deleted there; on the command line `circuit.delete` works for whoever knows an id. powerCon itself creates no more than 1000.

**How it was found.** Split off from entry 15; by reading, not verified at runtime.

**Blocked on:** nothing
