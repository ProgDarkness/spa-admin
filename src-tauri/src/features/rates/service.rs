use rusqlite::Connection;
use serde_json::{json, Value};

use super::model::{
    is_calendar_date, ExchangeRate, RatesError, DEFAULT_RATE_NAME, MAX_RATE_E4, MAX_RATE_NAME_LENGTH,
};
use super::repository;
use crate::features::audit::{AuditAction, AuditEntity, Diff};
use crate::features::named_records::record_change;

const DATE_FIELD: &str = "date";
const NAME_FIELD: &str = "name";
const RATE_FIELD: &str = "rateBsPerUsdE4";

fn require_calendar_date(date: &str) -> Result<(), RatesError> {
    if is_calendar_date(date) {
        Ok(())
    } else {
        Err(RatesError::Validation { field: DATE_FIELD })
    }
}

fn require_rate_name(name: Option<&str>) -> Result<String, RatesError> {
    match name {
        None => Ok(DEFAULT_RATE_NAME.to_string()),
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.len() > MAX_RATE_NAME_LENGTH {
                Err(RatesError::Validation { field: NAME_FIELD })
            } else {
                Ok(trimmed.to_string())
            }
        }
    }
}

fn require_rate_in_range(rate_bs_per_usd_e4: i64) -> Result<(), RatesError> {
    if (1..=MAX_RATE_E4).contains(&rate_bs_per_usd_e4) {
        Ok(())
    } else {
        Err(RatesError::Validation { field: RATE_FIELD })
    }
}

fn record(
    conn: &Connection,
    actor_id: i64,
    action: AuditAction,
    rate_id: i64,
    diff: Option<Diff>,
) -> Result<(), RatesError> {
    Ok(record_change(
        conn,
        actor_id,
        action,
        AuditEntity::ExchangeRate,
        rate_id,
        diff,
    )?)
}

fn rate_snapshot(rate: &ExchangeRate) -> Value {
    json!({ RATE_FIELD: rate.rate_bs_per_usd_e4 })
}

fn date_context(rate: &ExchangeRate) -> Value {
    json!({ DATE_FIELD: rate.date, NAME_FIELD: rate.name })
}

pub fn get_rate(conn: &Connection, date: &str) -> Result<Option<ExchangeRate>, RatesError> {
    require_calendar_date(date)?;
    Ok(repository::find_rate(conn, date)?.map(|stored| stored.rate))
}

pub fn list_rates_for_date(
    conn: &Connection,
    date: &str,
) -> Result<Vec<ExchangeRate>, RatesError> {
    require_calendar_date(date)?;
    Ok(repository::list_rates_for_date(conn, date)?)
}

pub fn upsert_rate(
    conn: &Connection,
    actor_id: i64,
    date: &str,
    name: Option<&str>,
    rate_bs_per_usd_e4: i64,
) -> Result<ExchangeRate, RatesError> {
    require_calendar_date(date)?;
    let normalized_name = require_rate_name(name)?;
    require_rate_in_range(rate_bs_per_usd_e4)?;
    match repository::find_rate_by_name(conn, date, &normalized_name)? {
        None => create_rate(conn, actor_id, date, &normalized_name, rate_bs_per_usd_e4),
        Some(existing) => update_rate(conn, actor_id, existing, rate_bs_per_usd_e4),
    }
}

fn create_rate(
    conn: &Connection,
    actor_id: i64,
    date: &str,
    name: &str,
    rate_bs_per_usd_e4: i64,
) -> Result<ExchangeRate, RatesError> {
    let id = repository::insert_rate(conn, date, name, rate_bs_per_usd_e4, actor_id)?;
    let created = ExchangeRate {
        id,
        date: date.to_string(),
        name: name.to_string(),
        rate_bs_per_usd_e4,
    };
    let diff = Diff::created(&json!({
        DATE_FIELD: created.date,
        NAME_FIELD: created.name,
        RATE_FIELD: created.rate_bs_per_usd_e4,
    }));
    record(conn, actor_id, AuditAction::Create, id, diff)?;
    Ok(created)
}

fn update_rate(
    conn: &Connection,
    actor_id: i64,
    existing: repository::StoredRate,
    rate_bs_per_usd_e4: i64,
) -> Result<ExchangeRate, RatesError> {
    if existing.rate.rate_bs_per_usd_e4 == rate_bs_per_usd_e4 {
        return Ok(existing.rate);
    }
    repository::apply_rate_value(conn, existing.id, rate_bs_per_usd_e4, actor_id)?;
    let updated = ExchangeRate {
        id: existing.id,
        date: existing.rate.date.clone(),
        name: existing.rate.name.clone(),
        rate_bs_per_usd_e4,
    };
    let diff = Diff::between_in_context(
        &date_context(&updated),
        &rate_snapshot(&existing.rate),
        &rate_snapshot(&updated),
    );
    record(conn, actor_id, AuditAction::Update, existing.id, diff)?;
    Ok(updated)
}

#[cfg(test)]
#[path = "service_test.rs"]
mod tests;
