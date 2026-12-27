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
| 11 | **Small findings from the reviews of M2** | Backend, Frontend | ◐ In progress — macOS/Windows look |
| 12 | **Texts of database errors may name connection data** (`Error::to_json`) | Backend | ✅ Done |
| 13 | **Small findings from the reviews and browser check of M3** | Frontend | ✅ Done 2026-12-21 |
| 14 | **Small findings from the reviews and browser check of M4** | Backend, Frontend, Ops | ◐ In progress — keychain on macOS and Windows |
| 15 | **One circuit that cannot be read keeps the whole window from loading** (`frontend/src/store.ts`) | Frontend, Backend | ✅ Done 2026-12-24 |
| 16 | **`powercon` panics when there is no display** (`run_app`) | Backend | ✅ Done 2026-12-24 |
| 17 | **Migration checksums may depend on the line endings of the checkout** | Ops | ✅ Done 2026-12-24 |
| 18 | **Small findings from working through entries 1 to 14** | Backend, Frontend, Ops | ✅ Done 2026-12-27 |
| 19 | **The release builds on `ubuntu-22.04`, which GitHub retires in April 2027** (`.github/workflows/ci.yml`) | Ops | ◐ In progress — works locally, not yet run by a release tag |
| 20 | **The release workflow's "tag is on main" check stops only mistakes** (`.github/workflows/ci.yml`) | Ops | ◐ In progress — owner's decision on D27 |
| 21 | **Small findings from the reviews of `crates/update`** | Backend | ✅ Done 2026-12-27 |
| 22 | **`rust-release` skill still describes egui apps** (optimized-workflow plugin) | Ops | ✅ Done 2026-12-24 |
| 23 | **A running powerCon keeps its storage when another one changes it** | Backend | ✅ Done 2026-12-24 |
| 24 | **More than 1000 circuits keep the window from loading** (`circuit.list`) | Frontend, Backend | ✅ Done 2026-12-24 |
| 25 | **Many circuits may load the window very slowly** (`load()` in `frontend/src/store.ts`) | Frontend, Backend | ✅ Done 2026-12-27 |
| 26 | **Menu entries are 16 px instead of the 14 px of the design system** (`rust-ui` skill, optimized-workflow plugin) | Frontend | ✅ Done 2026-12-27 |
| 27 | **Limits and a server test for `circuit.all`** (`crates/engine/src/cmd/circuit.rs`) | Backend | ☐ Open |
| 28 | **Two small findings in the store** (`crates/store/src/lib.rs`) | Backend | ☐ Open |
| 29 | **The value in a select field is 16 px next to 14 px options** (`rust-ui` skill, optimized-workflow plugin) | Frontend | ☐ Open |
| 30 | **A row stands twice in the revision history** (`docs/architecture.md`) | Docs | ☐ Open |
| 31 | **Loose ends of the switch to `aws-lc-rs`** (D18) | Ops, Docs | ☐ Open |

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

Done on 2026-12-21: settings changes are locked against each other and no longer follow a link, a too large or broken `config.json` is named and can be replaced (`settings.reset`), `gsettings` has a fixed path, the date picker opens beside the field, the mock follows the core, and HT/NT meters have more tests. Done on 2026-12-24: the frame, focus and drawer text rules moved from `frontend/src/App.vue` into the design system of the `rust-ui` skill.

**What is left.**

- The look of the system was tried on Linux only. The Windows part of `src-tauri/src/appearance.rs` compiles, the macOS part could not be compiled on Linux. Needs both systems.

**Blocked on:** the look on Windows and macOS: no access to either (postponed 2026-12-22).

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

**What is left.** The keychain was not tried on macOS or Windows; both need other computers.

**Checked** 2026-12-27: with KWallet (Plasma 6.8, wallet unlocked) `powercon-cli` keeps the password on `storage.change`, a new process connects with it, a refused password leaves the kept one alone, and the password is in no file of powerCon. After the entry was deleted from the wallet, the connection is refused. Not tried: a locked wallet, which asks for its own password.

**Done** 2026-12-22, see [Data](architecture.md#data) and D20, D22, D23 in [decisions.md](decisions.md):

- `storage.check` finds out whether the user may create tables. A missing right, tables created only half, the database of another program and a `COMMIT` without an answer have their own messages; after the last one the window reads the data again.
- A stored password counts only for the kind of connection it was entered for and for a host name in any case, stays in the keychain when `storage.change` leaves its server (owner), and the previous one is put back when the settings cannot be saved. `PGPASSWORD` is never sent.
- A command that waited while the storage changed is refused, and the window says where entries go while a new one connects; after the switch it drops the old data at once.
- A query gives at most 200,000 rows, `run <id> -` refuses more than 1 MiB, and `cargo xtask databases` has a random password and keeps the key off the disk.
- With GNOME Keyring in a container, keeping, using and removing a password works; without a session bus or a secret service the message says so.

**No change, on purpose.** An unreadable `config.json` can be replaced since entry 11. MySQL and MariaDB cannot undo half a migration, and emptying the database is left to the user. `sqlx` offers no way to unset the other `PG…` variables or to limit a single row. An I/O error of kind `InvalidData` on a connection comes only from TLS. `storage.change` waits for the command that uses the old database. The design system has no green, so success and information share a colour; for the fields without a label see entry 13.

**How it was found.** Code and security review and browser check of M4, and the reviews of entry 3.

**Blocked on:** no access to macOS and Windows (postponed 2026-12-22)

<a id="15"></a>
## 15. One circuit that cannot be read keeps the whole window from loading — ✅ Done 2026-12-24

The error stays with the circuit: the others load, and the circuit can be deleted without its meters being read (`circuit()` in `frontend/src/store.ts`, `circuit.delete`). What was it: `circuit.show` stood outside the `try`, and `circuit.delete` read the meters even when confirmed. More than 1000 circuits is entry 24.

<a id="16"></a>
## 16. `powercon` panics when there is no display — ✅ Done 2026-12-24

`run_app` (`src-tauri/src/lib.rs`) starts GTK itself and returns an error without a display, so the program ends with a message and exit code 1; test in `apps/powercon/tests/no_display.rs`. What was it: a panic inside `tao`/GTK and exit code 101.

<a id="17"></a>
## 17. Migration checksums may depend on the line endings of the checkout — ✅ Done 2026-12-24

`.gitattributes` checks the files in `crates/store/migrations` out with LF on every system, so all builds carry the same checksums. Was it: `sqlx` checksums the bytes of a migration, so a Windows checkout with `autocrlf` could make a build that took a database created on Linux for the one of another program.

<a id="18"></a>
## 18. Small findings from working through entries 1 to 14 — ✅ Done 2026-12-27

**Done** 2026-12-27: `cargo xtask databases`, which sets MySQL and MariaDB to `READ-COMMITTED` and checks that a read still sees one state, passes. Without the `SET TRANSACTION ISOLATION LEVEL` statement in `crates/store/src/lib.rs` that check fails on MySQL and MariaDB, as it should.

**Done** 2026-12-24: the message for too many price periods names their number; the focus returns to the row menu button after its dialog closes; a `config.json` that breaks while the window is open offers its replacement at once; saving keeps the permissions of `config.json` (Unix); `cargo xtask databases` writes its certificate to the target directory.

**How it was found.** Work on and reviews of entries 1 to 14; where nothing else is said, by reading.

<a id="19"></a>
## 19. The release builds on `ubuntu-22.04`, which GitHub retires in April 2027 — ◐ In progress

**What is left.** The new release job has not run on GitHub: it starts only for a release tag. Only GitHub's own actions (checkout, Node.js, upload) are untried in the container; if one fails, the job stops before anything is signed or published.

**Checked** 2026-12-27: the job's own steps, taken from `ci.yml`, ran locally in the same `ubuntu:22.04` image, from the packages to the AppImage, which starts and names its version. The installed packages are enough, and the program needs glibc 2.34 or newer (22.04 has 2.35).

**Done** 2026-12-24: the release is built in an `ubuntu:22.04` container (pinned by digest) on `ubuntu-latest`, so the AppImage still runs on the same oldest system (D29). The check runs on `ubuntu-latest` without a container: its binary is not shipped, and as root a test of the updater would fail.

**Was it:** the runner label is deprecated since 2026-09-17, has announced brownouts and is removed on 2027-04-17 (actions/runner-images #14254).

**How it was found.** Work on the release pipeline, web search.

**Blocked on:** the next release tag

<a id="20"></a>
## 20. The release workflow's "tag is on main" check stops only mistakes — ◐ In progress

**What happens.** The check is part of the workflow of the tagged commit, and `main` is not protected. Somebody with an admin token, such as a local tool that uses it, can tag any commit with a changed workflow and get it signed. D27 accepts a taken-over account; protecting `main` would not close this either.

**How it was found.** Security review of the release pipeline.

**What was checked (2026-12-27, GitHub's documentation and the settings, read only).** A changed workflow is not even needed: a changed source on `main` with a tag is signed too. The key is already in the environment `release`, for tags `*.*.*` only, and only admins may create such a tag. The owner's SSH key and every token of the owner that may push count as an admin there, and two-factor login, on which D27 relies, does not ask when one is used. More rules in GitHub do not close this: a classic token with the scope `repo` may [change the environment](https://docs.github.com/en/rest/deployments/environments) and [approve a waiting job](https://docs.github.com/en/rest/actions/workflow-runs) by itself. `updater.md` (Safety) says so now. The pipeline is unchanged.

**What is missing.** The owner chooses one:

- **A. Accept it (recommended).** D27 already turned down a step by hand for every release. It gets the sentence: "A stolen token or SSH key with write access counts as a taken-over account; two-factor login does not protect from it." Nothing else to do.
- **B. A, and a release waits for a click.** Settings → Environments → `release`: add yourself under "Required reviewers", leave "Prevent self-review" off (there is no second person), switch off "Allow administrators to bypass". Stops a tag set by mistake and a stolen SSH key, not a stolen `repo` token. The workflow stays as it is.
- **C. Sign on the owner's computer.** The only one that takes the key out of GitHub; every release then needs a step by hand. In this order, so that no release is stuck:
  1. Check that the backup key signs a file that `minisign -V -H -p packaging/minisign.pub` accepts. With the same key the installed apps keep updating.
  2. Change the job `release`: no signing, no environment, and it ends with the draft. Add a script that downloads the AppImage of the draft, signs it with the same comment (`file:… version:…`), uploads the `.minisig` and publishes.
  3. Make one release that way, then delete `MINISIGN_SECRET_KEY` and `MINISIGN_PASSWORD` from the environment.

**Blocked on:** the owner's decision between A, B and C

<a id="21"></a>
## 21. Small findings from the reviews of `crates/update` — ✅ Done 2026-12-27

**Done** 2026-12-27: TLS goes through `aws-lc-rs` instead of `ring`, which `rustls` deprecates (D18, owner). `cargo xtask ci` and `cargo xtask databases` pass, and in the `ubuntu:22.04` container of the release `powercon` builds with the packages installed there, needs glibc 2.34 as before and asks GitHub for updates. Windows and macOS: entry 31.

**Done** 2026-12-24: a download ends after 30 seconds without data, and a slow line has three hours for it; there is still no button to cancel. `cleanup` deletes nothing while a `.new` file is less than an hour old, because another window may be installing. Only the window can install (`Session::allow_update`), so on Windows and macOS the command line cannot be replaced by the window program. See [updater.md](updater.md).

**How it was found.** Code and security review of `crates/update`, by reading; the deprecation by clippy.

<a id="22"></a>
## 22. `rust-release` skill still describes egui apps — ✅ Done 2026-12-24

The skill `rust-release` of the optimized-workflow plugin describes Tauri apps: `raise.rs`, `browser.rs`, "Report a problem", restart and tray, and its updater copy behaves like [the updater here](updater.md). What was it: parts were still egui code.

<a id="23"></a>
## 23. A running powerCon keeps its storage when another one changes it — ✅ Done 2026-12-24

Commands on the data are refused until `storage.reopen`, and the window follows by itself (D31). What was it: `Session` opened the database once and went on writing to the old one.

<a id="24"></a>
## 24. More than 1000 circuits keep the window from loading — ✅ Done 2026-12-24

`circuit.list` gives every circuit, so the window loads them and each can be deleted; only the total in "All circuits" refuses more than 1000 ([Data](architecture.md#data)). What was it: `Tx::circuits` failed with `count`, and so did the list.

<a id="25"></a>
## 25. Many circuits may load the window very slowly — ✅ Done 2026-12-27

One command, `circuit.all`, now answers all the window shows ([Commands](architecture.md#commands)). Measured without the window, local SQLite, a meter with 60 readings and three price periods each: 1000 circuits from 1.3 s to 0.4–0.6 s, 3000 from 3.0 s to 1.1–1.4 s. On a server a circuit costs 3 round trips instead of 23 (PostgreSQL) or 27 (MySQL, MariaDB); that is counted in the code, not measured. What was it: `load()` sent four commands per circuit, each with its own transaction, and `consumption.all` read everything once more.

<a id="26"></a>
## 26. Menu entries are 16 px instead of the 14 px of the design system — ✅ Done 2026-12-27

Menu entries, the lists of select fields included, are 14 px (subtitles 12 px), set in `design-system.css` of the `rust-ui` skill and its copy in `frontend/src/plugins`; the drawer is unchanged. What was it: they were drawn with Vuetify's 16 px.

<a id="27"></a>
## 27. Limits and a server test for `circuit.all` — ☐ Open

**What happens.** The window loads with this one command, which holds the data lock for the whole load.

- Each step may take ten seconds, but there is no limit for the whole. With many circuits on a slow or hostile server, other commands on the data wait, probably also the change to another storage.
- The 200,000 rows count per query, not for the answer: a manipulated database with many full circuits could use up the memory.
- `cargo xtask databases` runs only the storage tests, so the command never runs against a server. The new transaction after a failed query is needed on PostgreSQL only; the test on SQLite would probably pass without it.

**How it was found.** Code and security review of entry 25, by reading; not verified at runtime.

**Blocked on:** nothing; the server test needs a running Docker daemon

<a id="28"></a>
## 28. Two small findings in the store — ☐ Open

**What happens.**

- When a `ROLLBACK` on the local file fails once, `broken` stays set. Only a server is connected again, so every further command answers `unreachable` until powerCon is started again or the storage changes (`Store::transaction`).
- The text of a server's error is cut with `short()` for most kinds, but not for `Error::Database`, so a server can send a very long message to the window.

**How it was found.** Reviews of entry 25, by reading; not verified at runtime.

**Blocked on:** nothing

<a id="29"></a>
## 29. The value in a select field is 16 px next to 14 px options — ☐ Open

**What happens.** Since entry 26 the options of a select field are 14 px, but the chosen value in the field is still drawn with Vuetify's 16 px. Other input fields are probably the same (not checked). It belongs in `design-system.css` of the skill, then in the copy in `frontend/src/plugins`.

**How it was found.** Browser check of entry 26.

**Blocked on:** nothing

<a id="30"></a>
## 30. A row stands twice in the revision history — ☐ Open

**What happens.** "2026-12-22 | minor | Release notes and About window" is there twice; the second one stands between two rows of 2026-12-21.

**How it was found.** Work on entry 25.

**Blocked on:** nothing

<a id="31"></a>
## 31. Loose ends of the switch to `aws-lc-rs` — ☐ Open

**What happens.**

- The copy of `crates/update` in the `rust-release` skill and the table in the `rust-app` skill (`references/workspace.md`) still name `ring`. The crate is meant to be the same in every app (D25).
- `aws-lc-sys` was built only on Linux. On Windows it needs NASM or its prebuilt objects; check with the packages of M6, macOS as well.
- `CLAUDE.md` allows C code only as bundled SQLite and the webview; the exception for TLS (D18) is missing there, already since `ring`.

**How it was found.** Work on and code review of entry 21; by reading.

**Blocked on:** nothing for the skills and `CLAUDE.md`; M6 for Windows and macOS
