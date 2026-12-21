-- Prices are whole millionths of a euro: per kWh for energy, per month for the base price. The first column
-- holds the single price or HT; the second holds NT and is NULL for a single price.
CREATE TABLE price (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    circuit_id INTEGER NOT NULL REFERENCES circuit (id) ON DELETE CASCADE,
    day DATE NOT NULL, -- valid from
    price_1 INTEGER NOT NULL,
    price_2 INTEGER,
    base INTEGER NOT NULL,
    UNIQUE (circuit_id, day)
);
