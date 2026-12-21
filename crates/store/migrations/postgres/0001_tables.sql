-- The tables of migrations/sqlite, where the columns are explained.
CREATE TABLE circuit (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name TEXT NOT NULL
);

CREATE TABLE meter (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    circuit_id BIGINT NOT NULL REFERENCES circuit (id) ON DELETE CASCADE,
    number TEXT NOT NULL,
    ht_second BOOLEAN NOT NULL,
    installed DATE NOT NULL,
    start_1 BIGINT NOT NULL,
    start_2 BIGINT,
    removed DATE,
    end_1 BIGINT,
    end_2 BIGINT
);
CREATE INDEX meter_circuit ON meter (circuit_id);

CREATE TABLE reading (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    meter_id BIGINT NOT NULL REFERENCES meter (id) ON DELETE CASCADE,
    day DATE NOT NULL,
    value_1 BIGINT NOT NULL,
    value_2 BIGINT,
    UNIQUE (meter_id, day)
);

CREATE TABLE price (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    circuit_id BIGINT NOT NULL REFERENCES circuit (id) ON DELETE CASCADE,
    day DATE NOT NULL,
    price_1 BIGINT NOT NULL,
    price_2 BIGINT,
    base BIGINT NOT NULL,
    UNIQUE (circuit_id, day)
);
