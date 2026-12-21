# powerCon — Backlog

**Last reviewed:** 2026-12-21

Status legend: **✅ Done** · **◐ In progress** · **☐ Open** · **⚠ Reopened** · **✖ Dropped**

Numbers are permanent. They are never renumbered or reused, and shipped entries stay.

## Overview

| # | Task | Scope | Status |
|---|---|---|---|
| 1 | **Gaps in the `cargo xtask` checks** | Ops | ☐ Open |
| 2 | **Panic guard of `Session::run` has no test** | Backend | ☐ Open |
| 3 | **Commands run one at a time** (`src-tauri/src/lib.rs`) | Backend | ☐ Open — confirm intent |
| 4 | **Missing `frontend/dist` gives a blank window without a message** | Backend | ☐ Open |
| 5 | **`powercon --version` prints nothing in a Windows release build** | Backend | ☐ Open |
| 6 | **CSP allows inline styles** | Frontend | ☐ Open — confirm intent |
| 7 | **Frontend rules nothing enforces** | Frontend | ☐ Open |
| 8 | **`npm audit` reports `minimatch` below `@vue/test-utils`** | Frontend | ☐ Open |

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
## 2. Panic guard of `Session::run` has no test — ☐ Open

**What happens.** `Session::run` (`crates/engine/src/lib.rs`) turns an escaped panic into `Error::Panic`, but no test proves it. The registry is static, so a test cannot add a panicking command.

**How it was found.** Code review of M0.

**Blocked on:** nothing; fits M1, when the registry grows.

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
