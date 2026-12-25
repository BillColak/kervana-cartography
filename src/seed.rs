use crate::db;
use rusqlite::Connection;

/// Whether this is still the starter map, with nothing in it that somebody could miss.
pub fn untouched(conn: &Connection) -> Result<bool, String> {
    let text = |e: rusqlite::Error| e.to_string();
    let work: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM step_results) OR EXISTS(SELECT 1 FROM framework_results)
                 OR EXISTS(SELECT 1 FROM research_jobs)",
            [],
            |r| r.get(0),
        )
        .map_err(text)?;
    let fresh = Connection::open_in_memory().map_err(text)?;
    db::init_tables(&fresh).and_then(|_| seed_database(&fresh)).map_err(text)?;
    let starter = db::get_all_nodes(&fresh)?;
    let same = |n: &db::MarketNode| {
        let known = starter
            .iter()
            .any(|s| (&s.id, &s.label, &s.markdown, &s.parent_id) == (&n.id, &n.label, &n.markdown, &n.parent_id));
        known && n.updated_at == n.created_at
    };
    Ok(!work && db::get_all_nodes(conn)?.iter().all(same))
}

pub fn seed_database(conn: &Connection) -> rusqlite::Result<()> {
    // Only a new database gets the starter map. Someone who deleted every niche wants an empty one.
    let seeded: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM nodes", [], |row| row.get(0))?;
    conn.execute_batch("PRAGMA user_version = 1")?;
    if seeded > 0 || count > 0 {
        return Ok(());
    }

    let now = db::born();

    // Root node
    conn.execute(
        "INSERT INTO nodes (id, label, level, color, markdown, parent_id, x, y, width, height, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        rusqlite::params![
            "root",
            "3 Core Markets",
            "root",
            "#6B7280",
            "The three fundamental human desires that drive all markets.",
            None::<String>,
            400.0,
            50.0,
            200.0,
            100.0,
            now,
            now
        ],
    )?;

    // Health market
    conn.execute(
        "INSERT INTO nodes (id, label, level, color, markdown, parent_id, x, y, width, height, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        rusqlite::params![
            "health",
            "Health",
            "core-market",
            "#06B6D4",
            "Physical, mental, and emotional wellbeing.",
            "root",
            100.0,
            250.0,
            200.0,
            100.0,
            now,
            now
        ],
    )?;

    // Wealth market
    conn.execute(
        "INSERT INTO nodes (id, label, level, color, markdown, parent_id, x, y, width, height, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        rusqlite::params![
            "wealth",
            "Wealth",
            "core-market",
            "#A855F7",
            "Financial security and prosperity.",
            "root",
            400.0,
            250.0,
            200.0,
            100.0,
            now,
            now
        ],
    )?;

    // Relationships market
    conn.execute(
        "INSERT INTO nodes (id, label, level, color, markdown, parent_id, x, y, width, height, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        rusqlite::params![
            "relationships",
            "Relationships",
            "core-market",
            "#EF4444",
            "Love, connection, and social bonds.",
            "root",
            700.0,
            250.0,
            200.0,
            100.0,
            now,
            now
        ],
    )?;

    // Create edges
    conn.execute(
        "INSERT INTO edges (id, source_id, target_id, color) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params!["edge_root_health", "root", "health", "#06B6D4"],
    )?;

    conn.execute(
        "INSERT INTO edges (id, source_id, target_id, color) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params!["edge_root_wealth", "root", "wealth", "#A855F7"],
    )?;

    conn.execute(
        "INSERT INTO edges (id, source_id, target_id, color) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params!["edge_root_relationships", "root", "relationships", "#EF4444"],
    )?;

    Ok(())
}
