use rusqlite::{params_from_iter, types::Value, Connection, Transaction};
use serde::Serialize;

use super::errors::BackupError;
use super::restore::{open_for_verification, StagedRestore};
use crate::db::DbError;

#[derive(Serialize, specta::Type, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MergeSummary {
    pub rows_processed: u64,
}

struct TableMergeSpec {
    table: &'static str,
    conflict_target: &'static str,
    do_nothing: bool,
}

const MERGE_SPECS: &[TableMergeSpec] = &[
    TableMergeSpec {
        table: "users",
        conflict_target: "id",
        do_nothing: false,
    },
    TableMergeSpec {
        table: "services",
        conflict_target: "id",
        do_nothing: false,
    },
    TableMergeSpec {
        table: "resources",
        conflict_target: "id",
        do_nothing: false,
    },
    TableMergeSpec {
        table: "payment_methods",
        conflict_target: "id",
        do_nothing: false,
    },
    TableMergeSpec {
        table: "exchange_rates",
        conflict_target: "date, name",
        do_nothing: false,
    },
    TableMergeSpec {
        table: "clients",
        conflict_target: "id",
        do_nothing: false,
    },
    TableMergeSpec {
        table: "appointments",
        conflict_target: "id",
        do_nothing: false,
    },
    TableMergeSpec {
        table: "appointment_payments",
        conflict_target: "id",
        do_nothing: false,
    },
    TableMergeSpec {
        table: "audit_log",
        conflict_target: "id",
        do_nothing: true,
    },
];

fn table_columns(conn: &Connection, table: &str) -> Result<Vec<String>, DbError> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let cols = stmt
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(cols)
}

fn build_upsert_sql(spec: &TableMergeSpec, columns: &[String]) -> String {
    let cols = columns.join(", ");
    let placeholders = (1..=columns.len())
        .map(|i| format!("?{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    let conflict_clause = if spec.do_nothing {
        format!("ON CONFLICT({}) DO NOTHING", spec.conflict_target)
    } else {
        let updates = columns
            .iter()
            .filter(|col| *col != "id" && *col != "created_at" && *col != "created_by")
            .map(|col| format!("{col} = excluded.{col}"))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "ON CONFLICT({}) DO UPDATE SET {updates}",
            spec.conflict_target
        )
    };
    format!(
        "INSERT INTO {} ({cols}) VALUES ({placeholders}) {conflict_clause}",
        spec.table
    )
}

fn merge_table(
    source: &Connection,
    tx: &Transaction<'_>,
    spec: &TableMergeSpec,
) -> Result<u64, DbError> {
    let columns: Vec<String> = table_columns(source, spec.table)?
        .into_iter()
        .filter(|col| spec.conflict_target == "id" || col != "id")
        .collect();
    let select_sql = format!("SELECT {} FROM {}", columns.join(", "), spec.table);
    let mut select_stmt = source.prepare(&select_sql)?;
    let upsert_sql = build_upsert_sql(spec, &columns);
    let mut upsert_stmt = tx.prepare(&upsert_sql)?;
    let col_count = columns.len();
    let mut rows = select_stmt.query([])?;
    let mut count = 0u64;
    while let Some(row) = rows.next()? {
        let mut values = Vec::with_capacity(col_count);
        for idx in 0..col_count {
            values.push(row.get::<_, Value>(idx)?);
        }
        upsert_stmt.execute(params_from_iter(values))?;
        count += 1;
    }
    Ok(count)
}

/// Merges all domain data from `source` into `target` idempotently using upserts.
/// Existing rows are updated without duplication, new rows are inserted, and
/// local-only rows in `target` are preserved.
pub fn merge_connections(
    source: &Connection,
    target: &mut Connection,
) -> Result<MergeSummary, BackupError> {
    Ok(merge_connections_db(source, target)?)
}

fn merge_connections_db(
    source: &Connection,
    target: &mut Connection,
) -> Result<MergeSummary, DbError> {
    let tx = target.transaction()?;
    let mut rows_processed = 0u64;
    for spec in MERGE_SPECS {
        rows_processed += merge_table(source, &tx, spec)?;
    }
    tx.commit()?;
    Ok(MergeSummary { rows_processed })
}

pub fn merge_from_staged(
    target: &mut Connection,
    staged: &StagedRestore,
) -> Result<MergeSummary, BackupError> {
    staged.require_unchanged()?;
    let source = open_for_verification(&staged.restoring_path, &staged.key)?;
    merge_connections(&source, target)
}

#[cfg(test)]
#[path = "merge_test.rs"]
mod tests;
