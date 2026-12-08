CREATE TABLE exchange_rates_new (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    date TEXT NOT NULL
        CHECK (
            date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'
            AND date(date) IS date
            AND substr(date, 1, 4) BETWEEN '2000' AND '2099'
        ),
    name TEXT NOT NULL DEFAULT 'Principal'
        CHECK (length(trim(name)) > 0 AND length(name) <= 60),
    rate_bs_per_usd_e4 INTEGER NOT NULL
        CHECK (rate_bs_per_usd_e4 > 0 AND rate_bs_per_usd_e4 <= 100000000000),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M', 'now', 'localtime')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M', 'now', 'localtime')),
    created_by INTEGER REFERENCES users(id),
    updated_by INTEGER REFERENCES users(id),
    UNIQUE (date, name)
);

INSERT INTO exchange_rates_new (id, date, name, rate_bs_per_usd_e4, created_at, updated_at, created_by, updated_by)
SELECT id, date, 'Principal', rate_bs_per_usd_e4, created_at, updated_at, created_by, updated_by
FROM exchange_rates;

DROP TABLE exchange_rates;
ALTER TABLE exchange_rates_new RENAME TO exchange_rates;
