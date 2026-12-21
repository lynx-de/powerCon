# Changelog

Versions are tags (`YY.WW.NN`) on main.

## Unreleased

### Fixed
- A database server that is slow or does not answer no longer holds up the settings and the connection check.

## 26.52.01 — 2026-12-21

### New
- The data can live in a database on a PostgreSQL, MySQL or MariaDB server. The settings check the connection first; the password is kept in the keychain of the system, and the connection is encrypted with a checked certificate unless the settings say otherwise for a server in the own network.
- Electricity prices per circuit, with one price or HT and NT and a monthly base price. Each reading year shows what it cost, also when the price changed in between, and says when a price is missing.
- A history chart per reading year in kWh or euro, the change against the year before, and a page for all circuits together.
- The window records everything: circuits, meters with replacement, and readings for all meters on one page with a check while typing. Readings can be corrected, deleted and added later, also to a replaced meter, and a table shows the consumption per reading year.
- Settings for the language. Font, accent colour and light or dark follow the system.
- Circuits, meters and readings on the command line, with replacing a meter and the consumption per reading year. Data is stored in a local SQLite file.
- First window in German and English, following the language of the system.
