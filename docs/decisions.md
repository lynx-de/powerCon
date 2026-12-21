# powerCon: decisions

> **Last reviewed:** 2026-12-21 · **Last updated:** 2026-12-21 · **Change:** minor (D7)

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

## Revision history

| Date | Kind | Change |
|---|---|---|
| 2026-12-21 | minor | D7 |
| 2026-12-21 | new | D1 to D6 |
