-- Values are whole watt-hours. The first column holds register 1.8.0 of a normal meter or 1.8.1 of an HT/NT
-- meter; the second holds 1.8.2 and is NULL for a normal meter. Dates are ISO text.
CREATE TABLE circuit (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL
);

CREATE TABLE meter (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    circuit_id INTEGER NOT NULL REFERENCES circuit (id) ON DELETE CASCADE,
    number TEXT NOT NULL,
    ht_second BOOLEAN NOT NULL, -- 1.8.2 counts HT instead of 1.8.1
    installed DATE NOT NULL,
    start_1 INTEGER NOT NULL,
    start_2 INTEGER,
    removed DATE, -- NULL: in use
    end_1 INTEGER,
    end_2 INTEGER
);
CREATE INDEX meter_circuit ON meter (circuit_id);

CREATE TABLE reading (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    meter_id INTEGER NOT NULL REFERENCES meter (id) ON DELETE CASCADE,
    day DATE NOT NULL,
    value_1 INTEGER NOT NULL,
    value_2 INTEGER,
    UNIQUE (meter_id, day)
);
