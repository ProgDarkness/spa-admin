use rusqlite::Connection;

use super::merge_connections;
use crate::db::migrate;
use crate::features::rates::service::upsert_rate;

fn migrated_db() -> Connection {
    let mut conn = Connection::open_in_memory().unwrap();
    migrate(&mut conn).unwrap();
    let role_id: i64 = conn
        .query_row("SELECT id FROM roles LIMIT 1", [], |r| r.get(0))
        .unwrap();
    conn.execute(
        "INSERT INTO users (id, username, password_hash, role_id) VALUES (1, 'owner', 'hash', ?1)",
        [role_id],
    )
    .unwrap();
    conn
}

#[test]
fn merge_connections_upserts_without_duplicating_and_preserves_local_rows() {
    let source = migrated_db();
    let mut target = migrated_db();

    // Seed overlapping rate ("2026-11-12", "BCV") with different value in source vs target,
    // a source-only rate ("2026-11-12", "Paralelo"),
    // and a target-only rate ("2026-11-13", "Zelle").
    upsert_rate(&source, 1, "2026-11-12", Some("BCV"), 370_000).unwrap();
    upsert_rate(&source, 1, "2026-11-12", Some("Paralelo"), 400_000).unwrap();

    upsert_rate(&target, 1, "2026-11-12", Some("BCV"), 365_000).unwrap();
    upsert_rate(&target, 1, "2026-11-13", Some("Zelle"), 390_000).unwrap();

    let summary = merge_connections(&source, &mut target).unwrap();
    assert!(summary.rows_processed >= 3);

    let total: i64 = target
        .query_row("SELECT COUNT(*) FROM exchange_rates", [], |r| r.get(0))
        .unwrap();
    assert_eq!(total, 3);

    let bcv_rate: i64 = target
        .query_row(
            "SELECT rate_bs_per_usd_e4 FROM exchange_rates WHERE date = '2026-11-12' AND name = 'BCV'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(bcv_rate, 370_000);

    // Re-running merge is idempotent
    merge_connections(&source, &mut target).unwrap();
    let total_after: i64 = target
        .query_row("SELECT COUNT(*) FROM exchange_rates", [], |r| r.get(0))
        .unwrap();
    assert_eq!(total_after, 3);
}
