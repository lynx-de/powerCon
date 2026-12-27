# Update in the app: concept

> **Last reviewed:** 2026-12-22 · **Last updated:** 2026-12-27 · **Change:** minor (stolen token)

Written for powerCon first and meant for all our Rust apps with a public repository. Built: the version entry, the dialog, `crates/update` and the commands. Tried on Linux from 26.52.02 to 26.52.03. The decision is D25 in `decisions.md`, the order of work is M5 (Linux) and M6 (Windows and macOS) in `../ROADMAP.md`.

## Goal

The app always shows which version is installed and what that version brought. It looks for a new one when it starts and when the user asks. If there is one, a click installs it, with a progress bar. After the update the app asks to be restarted, because the new version only runs from then on.

## What the user sees

### Version button in the main menu

The last entry at the bottom of the menu on the left, below "Settings":

| State | Entry | Click |
|---|---|---|
| nothing new | "Version 26.52.01" | opens the dialog |
| searching | the same, with a loading animation | opens the dialog |
| update found | "Install update 27.02.01", accented | installs, opens the dialog |
| installing | "Installing update…", animation | opens the dialog |
| installed | "Please restart" | opens the dialog |
| failed | "Update failed" | opens the dialog |

While an update is offered, "Version 26.52.01" stays as a small entry of its own above it and opens the dialog. Otherwise nobody could read what is new before installing it.

### Dialog

```
powerCon                                      [x]
Installed version: 26.52.01

New in 27.02.01            (only when one is found)
  - …
New in 26.52.01
  - …
> Older versions

[=============>              ]  48 %  Downloading…

                [Close]  [Install update 27.02.01]
```

- **Release notes** of the installed version; when an update is found, those of the new version above them. Older versions are folded below. This is also the About window of M5; there is no second one.
- **One button for the update**, with the same states as in the menu: "Search for updates" → loading animation → "Install update 27.02.01". After a search without a result it says "powerCon is up to date".
- **Progress bar** during the update: download in percent, then "Installing…" without a percentage, because the swap takes only a moment.
- **After the update**, in place of the button: "powerCon 27.02.01 is installed. Please restart powerCon to use it."
- **When it fails:** the reason, "Try again" and the address of the release page for an update by hand. The running version stays as it is.
- Closing the dialog does not stop the update; the menu goes on showing it.

The search at the start stays silent when GitHub cannot be reached: the entry goes back to "Version 26.52.01". Only a search the user started reports it, in the dialog.

## Options

- **Tauri updater plugin.** Signatures are mandatory, which is good. It is built around Tauri's bundles and installers and needs signing keys; the `rust-release` skill plans a hand-built AppImage and a plain `.exe`. On Windows the install step closes the app, so the notice would have to come before the installation, not after it.
- **Crate `self_update`.** Reads GitHub releases and checks SHA-256. Its documentation does not mention AppImages, and by default it asks on the terminal. A dependency for what the next option already has.
- **Updater of the `rust-release` skill with an own update server.** Download, checksum and file swap exist as code. Somebody has to run and secure a server; neither powerCon nor iRetroSync has one configured. The roadmap of iRetroSync plans its releases through CraftLauncher; whether that can serve updates is open.
- **Updater of the `rust-release` skill with GitHub Releases (chosen by the owner, 2026-12-22).** The same code with GitHub as the source. No server, no token, and the release workflow of iRetroSync already publishes its Linux AppImage with checksums this way. Works only with a public repository, see "Private repositories".

## How it works

### Check

- `GET https://api.github.com/repos/<owner>/<repo>/releases/latest`, without credentials, `User-Agent: <App>/<version>`. GitHub leaves out drafts and pre-releases. It allows 60 such requests per hour and address; one per start is far below that.
- Versions are compared by number per part, so `26.52.01` equals `26.52.1`. Only a higher version is offered, never an older one.
- The answer is hostile input: capped size, every field checked. The text of the release holds the notes of the new version; the window shows them as text and never as HTML.
- With several versions in between, the dialog shows the notes of the newest. The others are in the list of older versions after the update.

### Release notes

`CHANGELOG.md` is compiled into the program, as in the `rust-release` skill (`assets/changelog.rs`), so the notes of the installed version need no network. The release pipeline takes the text of the GitHub release from the same section. The notes are English in both languages of the window; only the headings (New, Fixed, …) are translated.

### Download

- The file for the platform: `<app>-linux-x86_64.AppImage`, `<app>-windows-x86_64.exe`, `<app>-macos-aarch64`.
- Its address must be `https://github.com/<owner>/<repo>/releases/download/…`. The only redirect allowed is to `https://*.githubusercontent.com`. For the tests the source address is a parameter of the crate, and plain HTTP is accepted only to this computer; the app always passes its fixed repository, never a value from the window or the settings.
- At most 400 MiB. It ends after 30 seconds without data; as long as data comes it may take three hours. There is no button to cancel it.
- **Checksum first:** the SHA-256 of the download must match the `digest` GitHub lists for the file. If not, the download is damaged: it is thrown away, and the dialog says so and offers "Try again". A file without a `digest` is not installed.
- **Then the signature:** next to the file lies `<file>.minisig`. The signature must fit the public key in the app, and the signed comment must name this file and this version, so nobody can offer an old version as a new one. Without a valid signature nothing is installed. The signed comment is `file:<file name> version:<tag>`, for example `file:powercon-linux-x86_64.AppImage version:26.52.02`; the signature is the prehashed kind. The app compares the whole comment of the verified signature with the file name and version it expects, not a part of it.

### Install

- `assets/swap.rs` of the skill: write the new file next to the old one, move the old one aside, move the new one in, put the old one back if that fails. The next start removes what is left over, but nothing while a new file is less than an hour old: another powerCon may still be installing. This also works for a running `.exe`.
- With an AppImage the file in `$APPIMAGE` is replaced, not the program inside the mount.
- No self-update for a build below `target/` (never offered), a program under `/usr` (the package manager does it) or a folder the user cannot write to (message with the release page).
- macOS: the program inside the `.app` is replaced. That fits the ad hoc signature; with a Developer ID the whole bundle has to be replaced.

## Where it goes in powerCon

- **`crates/update`** (new, L1, no other powerCon crate below it): check, download, swap. Repository, app name and version are parameters, so the file is the same in every app. HTTP through `ureq` with rustls and the certificates of the system, as in D18. `cargo xtask layers` has to know the crate.
- **`crates/engine`**: commands `app.releaseNotes`, `app.checkUpdate`, `app.installUpdate` and `app.updateStatus`. `app.installUpdate` checks again itself and takes no address or version from the window. The core keeps the one state (searching, found, bytes loaded of how many, installing, installed, failed), so menu and dialog never disagree, and an installed update is not offered again. `app.updateStatus` returns it; the window asks a few times per second while something runs, so no Tauri events and no wider capabilities are needed. None of them holds the lock of the data or the settings (D23), and only one install runs at a time. The command line can check; it does not install, because the release holds only the window, which would take its place: only a session the window opened (`Session::allow_update`) installs, any other refuses before it asks for anything. `app.checkUpdate` also says why this program cannot install what it found (`blocked`), and the window then offers no install.
- **`frontend`**: `VersionEntry.vue` in the menu of `App.vue` and `AboutDialog.vue`, both on the state in `store.ts`; texts in both catalogs, answers in `mock.ts`. The CSP stays as it is, because the core does the network.
- **CI**: the release has to carry the files under exactly these names, each with its `.minisig`.

## Several computers on one database

A new version may bring a migration. The first updated powerCon then changes the database on the server, and the others report "newer version" until they are updated too. The version entry in the menu has to work also when the data cannot be read, so the update is the way out.

## Safety

Every release is signed with `minisign`, one key pair per app (owner, 2026-12-22). The app holds the public key and checks with the crate `minisign-verify`, which has no dependencies. The public key is `packaging/minisign.pub`.

- **The private key is a secret of the GitHub repository**, in an environment that only release tags may use. The pipeline signs by itself, so a release needs no extra step.
- **What it protects from:** files swapped after the pipeline built them.
- **What it does not protect from:** somebody who takes over the GitHub account can let the pipeline sign their own program. The account is protected by two-factor login; the owner accepts the rest for these small projects. A key only on the owner's computer would close this gap, but every release would need a step by hand. A stolen token or SSH key of the owner is enough for the same, and two-factor login does not protect from that. The checks in the workflow and the rules in GitHub stop only mistakes: a key or token that may push can change the checks, a classic token with the scope `repo` also the rules ([TODO 20](TODO.md#20)).
- **Backup:** GitHub never shows a secret again, so the owner keeps the key a second time, with a password, outside of GitHub. If it is lost, no installed app accepts an update any more and everybody has to install once by hand.
- **Immutable releases** are switched on in the repository, so tag and files of a published release cannot be changed. The pipeline therefore attaches all files to a draft and publishes it last.

The signatures of the systems for the first start (Windows Authenticode, Apple Developer ID) are something else. They are decided in M6, when the packages for Windows and macOS are built.

## Private repositories

The updater is only for apps whose repository is public (owner, 2026-12-22). GitHub gives the releases of a private one only to somebody with a token, and a token inside the app could be read by everyone who has it.

An app with a private repository, such as iRetroSync today, does not get the updater by default: no search, no update button, no `crates/update`. It gets a solution of its own when it needs one. Version entry and dialog with the release notes need no network and fit every app.

## All our apps

1. Build and try it in powerCon (done).
2. Put it into the skills (done 2026-12-23, `rust-release`, `assets/update*`): the GitHub source into `assets/update.rs`, the version entry and the dialog as Vue components (today egui code), and the rule "updater only with a public repository; ask the owner for a private one".
3. Every other app with a public repository copies them and sets its repository and name.

The first version with the updater has to be installed by hand on every computer.

## Left out

- Checks while the app runs, a switch to turn the check off, a button "Restart now", updates without a click. The skill describes most of them; they can follow.

## Checks

- Unit tests against a small local HTTP server: newer, equal and older version, no release, no file for the platform, missing and wrong checksum, missing and wrong signature, signature of another file or version, too large, foreign address, foreign redirect.
- Swap tests of the skill, and one that a failed swap leaves the old program in place.
- Tests of the menu entry and the dialog for every state in both languages, and that notes with HTML in them stay text.
- The running version has a section in `CHANGELOG.md` (part of `cargo xtask ci`).
- By hand on Linux: an installed AppImage updates itself from one release to the next. With M6 the CI does the same for Windows and macOS.

## Sources

Read on 2026-12-22: <https://v2.tauri.app/plugin/updater/>, <https://github.com/jaemk/self_update>. The `digest` field and the redirect were seen in a real answer of GitHub for a public release.

## Revision history

| Date | Kind | Change |
|---|---|---|
| 2026-12-27 | minor | Safety: a stolen token or SSH key can have a program signed too |
| 2026-12-24 | minor | Download ends when it stalls, cleanup spares a running install, only the window installs |
| 2026-12-23 | minor | Tried from release to release; in the skills |
| 2026-12-23 | minor | Commands, menu entry and dialog built |
| 2026-12-22 | minor | `crates/update` built |
| 2026-12-22 | minor | Format of the signed comment; release pipeline written |
| 2026-12-22 | minor | Version entry and dialog built |
| 2026-12-22 | minor | Updates signed with a key in GitHub, besides the checksum |
| 2026-12-22 | major | Source decided (D25); version entry in the menu, dialog with release notes and progress bar instead of the bar at the top; only for public repositories |
| 2026-12-22 | new | Options and proposal |
