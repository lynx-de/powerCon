# powerCon: concept

> **Last reviewed:** 2026-12-21 · **Last updated:** 2026-12-24 · **Change:** minor (local data moves to a server)

## Purpose

powerCon records electricity meter readings and shows what was used and what it cost. The user reads their meters by hand and types the values in. The app keeps the history of a circuit intact when its meter is replaced.

Source: `Aufgabe.md`. Layout: draft B of `design/entwuerfe.html`, chosen by the owner on 2026-12-21.

## Terms

- **Circuit** (Stromkreis): what is measured, such as household, heat pump or wallbox. Consumption, costs and prices belong to the circuit.
- **Meter** (Stromzähler): the device, with its number, installation date, start readings and, once replaced, removal date and end readings. A circuit has any number of meters over time, one active at a time.
- **Register**: one counter of a meter. The kind is set per meter: normal (1.8.0) or HT/NT (1.8.1 and 1.8.2). Which of 1.8.1 and 1.8.2 is HT depends on the grid operator, so it can be swapped per meter; default is 1.8.1 = HT.
- **Reading** (Ablesung): one date with one value per register of the meter.
- **Reading year** (Ablesejahr): the time from one annual reading to the next, named after the year it closes. The annual reading of a year is the one closest to 31 December, from 1 December to 31 January. All other readings are interim readings.
- **Price period** (Preiszeitraum): belongs to one circuit and is valid from a date until the next one starts. It holds the energy price (one, or HT and NT) and the monthly base price.

## What the app does

- Create, rename and delete circuits; each has its own name. Deleting asks first and names how many readings go with it.
- Add a meter, choose its kind, replace it. Replacing takes the date, the end readings of the old meter and the start readings of the new one in one step. The kind may change with the meter.
- Enter readings for all active meters on one page. Consumption since the last reading appears while typing. A value below the last one is refused with a hint to replace the meter; an unusually high one only warns.
- Correct and delete readings. A correction is checked against the readings before and after it.
- Keep price periods per circuit.
- Show per circuit and for all circuits: consumption and cost per reading year, split into HT, NT and normal; comparison with the previous year; average per day; NT share; distribution over the circuits.
- Store the data locally (SQLite) or on a MySQL, MariaDB or PostgreSQL server. Moving from the local file to an empty database on a server can take the data along.
- German and English. The language follows the system, with a setting to override it.
- Linux, macOS and Windows.

## What it does not do

Feed-in (2.8.0), reading meters automatically, import and export, user accounts, forecasts, working offline against a remote database, keeping two storages in step, copying data from a server back to the computer. A meter that rolls over is handled as a replacement with the same number.

## Window

- Left: the circuits with consumption and cost of the last closed reading year, "Stromkreis anlegen…", and below them "Alle Stromkreise", "Strompreise" and "Einstellungen".
- Right: the chosen circuit with four figures, its meters as a timeline, and the tabs "Verlauf" and "Ablesungen". "Zähler wechseln…" and the main action "Ablesen" sit at the top.
- "Strompreise" shows the periods of one circuit at a time, with a choice of circuit on top. The draft still shows one shared list.
- "Verlauf" shows one bar per reading year. The draft still shows months.
- Look, font, accent colour and light/dark follow the `rust-ui` design system.

## How values are calculated

- Consumption between two readings of a meter is their difference per register. At a replacement the old meter counts up to its end reading and the new one from its start reading.
- Meters are read about once a year, in December. There are no monthly figures: they would only be the year divided by twelve.
- The consumption of a reading year is measured, not estimated. Interim readings and a replacement do not start a new year; the end and start readings of a replacement can be the annual reading.
- Reading years differ in length. Next to the measured consumption the view shows its dates, kWh per day and the value converted to 365 days. The comparison with the previous year uses kWh per day.
- A reading year is incomplete when it has fewer than 304 days (the shortest time between two annual readings, 31 January to 1 December) or when no meter was in use for a while. It shows the measured consumption, its dates and kWh per day over the days with a meter. Instead of the value converted to 365 days it says "incomplete year", and the next year is not compared with it.
- Without an annual reading the period runs on to the next one and is shown as one bar over several years, such as "2024–2025". The first period starts with the start reading of the first meter.
- The time since the last annual reading is open: it shows "no annual reading yet" instead of a figure.
- "Alle Stromkreise" adds up the reading years with the same name, even if their dates differ by some days.
- When a price changes between two readings, the consumption between them is spread evenly over the days. Such costs are marked as calculated. A reading on the day of the change makes them exact.
- Energy cost uses the price valid on each day. The base price counts per calendar month, by days when it changes within a month.
- Days without a price give no cost. The view says that a price is missing instead of showing 0.
- Readings are stored as whole watt-hours and prices as whole millionths of a euro per kWh, never as floating point, so all databases calculate the same. Currency is the euro.

The NT share is NT in relation to HT and NT together; consumption on a normal register does not count.

## Worked example

One normal meter, installed 31.12.2024 at 1000 kWh, read on 31.12.2025 at 4650 kWh: 3650 kWh in 365 days, 10 kWh a day. 30 ct/kWh from 31.12.2024, 40 ct/kWh from 01.07.2025, base price 10 € a month.

- 182 days before 1 July: 1820 kWh × 0.30 € = 546 €.
- 183 days from 1 July: 1830 kWh × 0.40 € = 732 €.
- Base price: 12 months × 10 € = 120 €.
- Cost of the year: 1398 €, marked as calculated. With a reading of 2820 kWh on 01.07.2025 it is the same money, no longer calculated.

## Architecture

Conventions of the `rust-app`, `rust-ui` and `rust-release` skills.

- `crates/model`: circuits, meters, readings, prices and all calculations; pure, no I/O.
- `crates/store`: storage through `sqlx`, one set of migrations per database kind.
- `crates/engine`: `Session` and the command registry. Every action is a command.
- `src-tauri` and `frontend`: Tauri 2 shell, Vue 3 and Vuetify; no business logic.
- `apps/powercon` and `apps/powercon-cli`: the window and the command line.

Charts are own small components with the design tokens; no chart library.

The storage settings are kept in the app's config file, the database password only in the system keychain. Remote connections use TLS with certificate check; turning it off is an explicit setting for a server in the own network.

## Checks

- Unit tests in `model` for replacement, HT/NT, change of kind, price change between two readings, a reading in January, a year without a reading, interim reading, leap day and missing price.
- The same storage tests against SQLite and, in containers on ports 20000–29999, MySQL, MariaDB and PostgreSQL.
- A test that the German and English catalogs have the same keys.
- `cargo xtask ci` as the gate.

## Milestones

See `ROADMAP.md`.

## Decisions

Recorded in `decisions.md`.

## Revision history

| Date | Kind | Change |
|---|---|---|
| 2026-12-24 | minor | Local data can be copied to an empty server (D30) |
| 2026-12-21 | minor | Worked example for prices |
| 2026-12-21 | minor | Incomplete reading years (D10) |
| 2026-12-21 | major | Evaluation per reading year instead of per month (D7) |
| 2026-12-21 | minor | Approved by the owner; milestones moved to `ROADMAP.md` |
| 2026-12-21 | new | First draft |
