use rusqlite::{params, Connection, OptionalExtension, Row};

use super::model::ExchangeRate;
use crate::db::DbError;

const RATE_SQL: &str = "SELECT id, date, name, rate_bs_per_usd_e4 FROM exchange_rates";

const EXPECTED_AFFECTED_ROWS: usize = 1;

const LOCAL_MINUTE: &str = "strftime('%Y-%m-%dT%H:%M', 'now', 'localtime')";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredRate {
    pub id: i64,
    pub rate: ExchangeRate,
}

fn stored_rate(row: &Row<'_>) -> rusqlite::Result<StoredRate> {
    let id: i64 = row.get(0)?;
    Ok(StoredRate {
        id,
        rate: ExchangeRate {
            id,
            date: row.get(1)?,
            name: row.get(2)?,
            rate_bs_per_usd_e4: row.get(3)?,
        },
    })
}

pub fn list_rates(conn: &Connection) -> Result<Vec<ExchangeRate>, DbError> {
    let mut statement = conn.prepare(&format!("{RATE_SQL} ORDER BY date DESC, name ASC"))?;
    let rates = statement
        .query_map([], stored_rate)?
        .map(|stored| stored.map(|found| found.rate))
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rates)
}

pub fn list_rates_for_date(conn: &Connection, date: &str) -> Result<Vec<ExchangeRate>, DbError> {
    let mut statement = conn.prepare(&format!("{RATE_SQL} WHERE date = ?1 ORDER BY name ASC"))?;
    let rates = statement
        .query_map([date], stored_rate)?
        .map(|stored| stored.map(|found| found.rate))
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rates)
}

pub fn find_rate(conn: &Connection, date: &str) -> Result<Option<StoredRate>, DbError> {
    let found = conn
        .query_row(
            &format!("{RATE_SQL} WHERE date = ?1 ORDER BY id ASC LIMIT 1"),
            [date],
            stored_rate,
        )
        .optional()?;
    Ok(found)
}

pub fn find_rate_by_name(
    conn: &Connection,
    date: &str,
    name: &str,
) -> Result<Option<StoredRate>, DbError> {
    let found = conn
        .query_row(
            &format!("{RATE_SQL} WHERE date = ?1 AND name = ?2"),
            params![date, name],
            stored_rate,
        )
        .optional()?;
    Ok(found)
}

pub fn insert_rate(
    conn: &Connection,
    date: &str,
    name: &str,
    rate_bs_per_usd_e4: i64,
    actor_id: i64,
) -> Result<i64, DbError> {
    conn.execute(
        "INSERT INTO exchange_rates (date, name, rate_bs_per_usd_e4, created_by, updated_by) \
         VALUES (?1, ?2, ?3, ?4, ?4)",
        params![date, name, rate_bs_per_usd_e4, actor_id],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn apply_rate_value(
    conn: &Connection,
    rate_id: i64,
    rate_bs_per_usd_e4: i64,
    actor_id: i64,
) -> Result<(), DbError> {
    let affected = conn.execute(
        &format!(
            "UPDATE exchange_rates SET rate_bs_per_usd_e4 = ?2, \
             updated_at = {LOCAL_MINUTE}, updated_by = ?3 WHERE id = ?1"
        ),
        params![rate_id, rate_bs_per_usd_e4, actor_id],
    )?;
    if affected == EXPECTED_AFFECTED_ROWS {
        Ok(())
    } else {
        Err(rusqlite::Error::StatementChangedRows(affected).into())
    }
}

#[cfg(test)]
#[path = "repository_test.rs"]
mod tests;
