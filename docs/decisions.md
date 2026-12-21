# powerCon: decisions

> **Last reviewed:** 2026-12-21 · **Last updated:** 2026-12-21 · **Change:** minor (D13 to D17)

## D1 — Layout: circuit first (owner, 2026-12-21)

Draft B of `design/entwuerfe.html`: circuits on the left, everything about one circuit on the right. It matches the data: a circuit with several meters over time.

## D2 — German and English from the start (owner, 2026-12-21)

More languages only add a catalog.

## D3 — Bundled SQLite (owner, 2026-12-21)

Exception to "no C bindings", as in iRetroSync D9.

## D4 — Prices belong to the circuit (owner, 2026-12-21)

Every circuit has its own price periods. No shared tariffs that are assigned to circuits.

## D5 — No chart library (2026-12-21)

The charts are stacked bars and simple lines. Own components follow the design tokens without a dependency.

## D6 — sqlx for all databases, with tokio inside the storage crate (owner, 2026-12-21)

The `rust-app` conventions say "no tokio in the apps". `sqlx` needs an async runtime, but covers SQLite, MySQL, MariaDB and PostgreSQL with one API. The runtime stays private to `crates/store`; everything above it is synchronous. The alternative is one separate driver per database and three times the query code.

## D7 — Evaluation per reading year, not per month (2026-12-21)

The owner reads the meters once a year, between the beginning and the end of December, with few exceptions. Monthly figures would be made up. A year therefore runs from one annual reading to the next, so its consumption is measured. Calendar years were the alternative; they would estimate up to a month at each end. The rule for the annual reading is in `concept.md`, "Terms"; nothing has to be marked by hand.

## D8 — "Unusually high" is more than three times the average before (2026-12-21)

A new or corrected reading, and the end reading of a replaced meter, is compared per day with everything the circuit used before it, across its meters. The warning needs at least 30 days to compare with. It never refuses a value. The threshold is a guess that should catch a digit too many without warning about a cold winter.

## D9 — Two readings equally close to 31 December: the earlier one counts (2026-12-21)

30 December and 1 January are both one day away. The earlier one lies in the year it closes.

## D10 — Incomplete reading years are not converted or compared (owner, 2026-12-21)

A circuit recorded from November on has a first reading year of two winter months. Converted to 365 days, a heat pump would show far too much, and the next year would look like a big saving. The measured consumption stays visible. The rule is in `concept.md`, "How values are calculated".

## D11 — The window translates errors, the core names them (2026-12-21)

`Error::to_json` gives the window a code, the values that belong to it and the English message. The texts are in the catalogs below `errors`; a test in the engine checks that every code has one in every language. The command line keeps the English message. Translating in Rust would need a second set of catalogs.

## D12 — Settings are a config file of the core (2026-12-21)

`config.json` holds language, accent and light/dark, so the command line can change them too, and M4 adds the storage there. A file that cannot be read is an error and is never overwritten. Accent and light/dark count only where the system names none.

## D13 — A single price covers HT and NT, HT/NT prices cover no normal consumption (2026-12-21)

The kind of a meter can change at a replacement, the price periods do not have to follow. One price is a real tariff for a two-register meter. A normal meter under HT and NT prices has no price; guessing which of the two applies would be made up.

## D14 — The base price counts every day of a reading year (2026-12-21)

Also days without a meter: the contract runs on. It is stored in millionths of a euro per month.

## D15 — A partly missing price shows the cost of the rest, marked (2026-12-21)

With no priced day at all there is no figure, only "price missing". With some, the sum of the priced part is shown with "price partly missing", and no change of cost against the year before.

## D16 — "Alle Stromkreise" groups by the whole name of a year (2026-12-21)

A period "2024–2025" of one circuit is not added to the year 2025 of another. A change against the year before is shown only when both hold the same circuits and every one is complete.

## D17 — Deleting a circuit with price periods asks first (2026-12-21)

Also a circuit without meters: its price periods are typed in by hand and would be gone.

## Revision history

| Date | Kind | Change |
|---|---|---|
| 2026-12-21 | minor | D13 to D17 |
| 2026-12-21 | minor | D11, D12 |
| 2026-12-21 | minor | D10 |
| 2026-12-21 | minor | D8, D9 |
| 2026-12-21 | minor | D7 |
| 2026-12-21 | new | D1 to D6 |
