# Changelog

Versions are tags (`YY.WW.NN`) on main.

## Unreleased

### Changed
- The window loads faster, above all with many circuits or a database on a distant server.
- Encrypted connections, for updates and to a database server, use post-quantum key exchange when the other side offers it.

## 26.52.04 — 2026-12-24

### New
- Changing the storage from this computer to an empty database on a server offers to copy the local data there. The local data stays as it was.

### Changed
- Disabled buttons are grey.

### Fixed
- Started without a display, the app ends with a message instead of crashing.
- When the command line changes the storage while the window is open, the window no longer goes on writing to the old one. It follows with its next action and says so.
- A circuit whose meters cannot be read no longer keeps the other circuits from loading, and it can be deleted.
- More than 1000 circuits, left by a change from outside, no longer keep the window from loading: they can be deleted there.
- The message about too many price periods names their number, not an energy.
- After a dialog from a row menu closes, the keyboard focus returns to the menu button.
- A `config.json` that breaks while the window is open can be replaced at once, without a restart.
- Saving the settings keeps stricter file permissions of `config.json`.
- The download of an update ends after 30 seconds without data instead of hanging for up to ten minutes, and a slow line has three hours for it.
- A powerCon that starts while another one installs an update no longer deletes the file that one is writing.

## 26.52.03 — 2026-12-23

### Changed
- No changes to the app itself. This version tries out the update from one release to the next.

## 26.52.02 — 2026-12-22

### New
- powerCon looks for a newer version when it starts and on request, and installs it with a progress bar. After a restart the new version runs.
- powerCon has its own icon.
- The last entry of the menu shows the version. It opens what this version and the ones before it brought.
- powerCon for Linux comes as an AppImage. It needs WebKitGTK 4.1 from the system.
- Starting powerCon again brings the open window to the front instead of opening a second one.

### Fixed
- A database server that is slow or does not answer no longer holds up the settings and the connection check.
- Showing data no longer waits for another powerCon that is saving.
- Correcting a reading also warns when the consumption after it becomes unusually high.
- On Linux and macOS a new local database can be read only by its user. An existing one keeps its permissions.
- The command line refuses a password in an argument, where others on the computer can see it; `run <id> -` reads it from standard input.
- The message for a name that does not fit says whether the circuit or the meter number is meant.
- Settings changed in the window and on the command line at the same moment are both kept.
- A settings file that cannot be read is now reported on every page and can be replaced there; the old file is kept.
- A settings file that is too large is reported as such.
- The date picker no longer covers the buttons of a dialog.
- In a narrow window the menu of a price period stays in sight.
- Screen readers announce the entries of row menus as menu items.
- A price that cannot be read no longer keeps the whole window from loading.
- When the sum of all circuits fails, the message names the circuit.
- "All circuits" shows the change against the year before also next to a merged period such as "2024–2025".
- "Check connection" also finds out whether the user may create tables, and a missing right has its own message.
- When the connection to a database server is lost while saving, the message says that the change may be saved, and the window shows the data again.
- A database that another program uses, or whose tables were created only half, is reported as such.
- A change that was still waiting when the storage was switched is refused instead of being made in the new database.
- While a new storage is connecting, the window says that entries still go to the present one; readings can be saved afterwards, and the storage cannot be changed while they are being saved.
- What was typed on "Enter readings" is dropped when the storage changes, so it cannot be saved to a meter of the other database.
- A stored password is used only for the kind of connection it was entered for, so never without encryption or certificate check unless you typed it there. For connections with one of these two settings, and for a server name with capital letters, it has to be entered once more.
- A password is not kept in the keychain when the settings cannot be saved.
- Two circuits can no longer be given the same name. Circuits that already share one keep it until renamed.
- A password in the environment variable `PGPASSWORD` is no longer sent.
- The command line refuses params over 1 MiB on standard input instead of cutting them.

## 26.52.01 — 2026-12-21

### New
- The data can live in a database on a PostgreSQL, MySQL or MariaDB server. The settings check the connection first; the password is kept in the keychain of the system, and the connection is encrypted with a checked certificate unless the settings say otherwise for a server in the own network.
- Electricity prices per circuit, with one price or HT and NT and a monthly base price. Each reading year shows what it cost, also when the price changed in between, and says when a price is missing.
- A history chart per reading year in kWh or euro, the change against the year before, and a page for all circuits together.
- The window records everything: circuits, meters with replacement, and readings for all meters on one page with a check while typing. Readings can be corrected, deleted and added later, also to a replaced meter, and a table shows the consumption per reading year.
- Settings for the language. Font, accent colour and light or dark follow the system.
- Circuits, meters and readings on the command line, with replacing a meter and the consumption per reading year. Data is stored in a local SQLite file.
- First window in German and English, following the language of the system.
