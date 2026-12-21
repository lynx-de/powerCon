-- The tables of migrations/sqlite, where the columns are explained. For MySQL and MariaDB. InnoDB: transactions and
-- foreign keys. MySQL ignores REFERENCES behind a column, so the foreign keys stand on their own.
CREATE TABLE circuit (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    name TEXT NOT NULL
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4;

CREATE TABLE meter (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    circuit_id BIGINT NOT NULL,
    number TEXT NOT NULL,
    ht_second BOOLEAN NOT NULL,
    installed DATE NOT NULL,
    start_1 BIGINT NOT NULL,
    start_2 BIGINT,
    removed DATE,
    end_1 BIGINT,
    end_2 BIGINT,
    FOREIGN KEY (circuit_id) REFERENCES circuit (id) ON DELETE CASCADE
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4;

CREATE TABLE reading (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    meter_id BIGINT NOT NULL,
    day DATE NOT NULL,
    value_1 BIGINT NOT NULL,
    value_2 BIGINT,
    UNIQUE (meter_id, day),
    FOREIGN KEY (meter_id) REFERENCES meter (id) ON DELETE CASCADE
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4;

CREATE TABLE price (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    circuit_id BIGINT NOT NULL,
    day DATE NOT NULL,
    price_1 BIGINT NOT NULL,
    price_2 BIGINT,
    base BIGINT NOT NULL,
    UNIQUE (circuit_id, day),
    FOREIGN KEY (circuit_id) REFERENCES circuit (id) ON DELETE CASCADE
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4;
