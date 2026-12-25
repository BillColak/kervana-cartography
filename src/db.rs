use rusqlite::{Connection, OptionalExtension, Result as SqliteResult};
use std::sync::Mutex;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MarketNode {
    pub id: String,
    pub label: String,
    pub level: String,
    pub color: String,
    pub markdown: String,
    pub tags: Vec<String>,
    pub pain_points: Vec<String>,
    pub audiences: Vec<String>,
    pub market_size: Option<String>,
    pub competition: Option<String>,
    pub validation_score: Option<f64>,
    pub parent_id: Option<String>,
    pub research_status: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub created_at: i64,
    pub updated_at: i64,
    pub fit_score: Option<f64>,
    /// How many frameworks the fit score rests on.
    pub fit_basis: i64,
    pub collapsed: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MarketEdge {
    pub id: String,
    pub source_id: String,
    pub target_id: String,
    pub color: String,
}

#[derive(Debug, Default)]
pub struct CreateNodeInput {
    pub label: String,
    pub level: String,
    pub color: String,
    pub parent_id: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
}

#[derive(Debug, Default)]
pub struct UpdateNodeInput {
    pub label: Option<String>,
    pub color: Option<String>,
    pub collapsed: Option<bool>,
    pub markdown: Option<String>,
    pub tags: Option<Vec<String>>,
    pub pain_points: Option<Vec<String>>,
    pub audiences: Option<Vec<String>>,
    pub market_size: Option<String>,
    pub competition: Option<String>,
    pub validation_score: Option<f64>,
    pub research_status: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// For `created_at`: the time, but never the same twice while the program runs. Together with the id it tells a niche
/// from the one that took its place.
pub fn born() -> i64 {
    static LAST: Mutex<i64> = Mutex::new(0);
    let mut last = LAST.lock().unwrap();
    *last = now().max(*last + 1);
    *last
}

pub fn new_id(conn: &Connection, prefix: &str) -> Result<String, String> {
    conn.query_row("SELECT ?1 || '_' || lower(hex(randomblob(8)))", [prefix], |r| r.get(0)).map_err(|e| e.to_string())
}

pub fn init_tables(conn: &Connection) -> SqliteResult<()> {
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS nodes (
            id TEXT PRIMARY KEY,
            label TEXT NOT NULL,
            level TEXT NOT NULL,
            color TEXT NOT NULL,
            markdown TEXT DEFAULT '',
            tags TEXT DEFAULT '[]',
            pain_points TEXT DEFAULT '[]',
            audiences TEXT DEFAULT '[]',
            market_size TEXT,
            competition TEXT,
            validation_score REAL,
            parent_id TEXT,
            research_status TEXT DEFAULT 'not-started',
            x REAL DEFAULT 0,
            y REAL DEFAULT 0,
            width REAL DEFAULT 200,
            height REAL DEFAULT 100,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        )",
        [],
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS edges (
            id TEXT PRIMARY KEY,
            source_id TEXT NOT NULL,
            target_id TEXT NOT NULL,
            color TEXT NOT NULL,
            FOREIGN KEY(source_id) REFERENCES nodes(id) ON DELETE CASCADE,
            FOREIGN KEY(target_id) REFERENCES nodes(id) ON DELETE CASCADE
        )",
        [],
    )?;

    conn.execute(
        "CREATE VIRTUAL TABLE IF NOT EXISTS nodes_fts USING fts5(
            id UNINDEXED,
            label,
            markdown,
            content='nodes',
            content_rowid='rowid'
        )",
        [],
    )?;

    // Columns added after the first release.
    for (name, definition) in [
        ("fit_score", "REAL"),
        ("fit_basis", "INTEGER NOT NULL DEFAULT 0"),
        ("collapsed", "INTEGER NOT NULL DEFAULT 0"),
    ] {
        let exists: bool =
            conn.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('nodes') WHERE name = ?1)", [name], |r| {
                r.get(0)
            })?;
        if !exists {
            conn.execute(&format!("ALTER TABLE nodes ADD COLUMN {name} {definition}"), [])?;
        }
    }

    // Triggers keep the search index in step with every write. The rebuild repairs indexes
    // written before the triggers existed.
    conn.execute_batch(
        "CREATE TRIGGER IF NOT EXISTS nodes_fts_insert AFTER INSERT ON nodes BEGIN
            INSERT INTO nodes_fts(rowid, id, label, markdown) VALUES (new.rowid, new.id, new.label, new.markdown);
         END;
         CREATE TRIGGER IF NOT EXISTS nodes_fts_delete AFTER DELETE ON nodes BEGIN
            INSERT INTO nodes_fts(nodes_fts, rowid, id, label, markdown)
            VALUES ('delete', old.rowid, old.id, old.label, old.markdown);
         END;
         CREATE TRIGGER IF NOT EXISTS nodes_fts_update AFTER UPDATE OF label, markdown ON nodes BEGIN
            INSERT INTO nodes_fts(nodes_fts, rowid, id, label, markdown)
            VALUES ('delete', old.rowid, old.id, old.label, old.markdown);
            INSERT INTO nodes_fts(rowid, id, label, markdown) VALUES (new.rowid, new.id, new.label, new.markdown);
         END;
         INSERT INTO nodes_fts(nodes_fts) VALUES ('rebuild');",
    )?;

    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS framework_results (
            node_id TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
            framework TEXT NOT NULL,
            score REAL NOT NULL,
            data TEXT NOT NULL,
            model TEXT NOT NULL,
            updated_at INTEGER NOT NULL,
            PRIMARY KEY (node_id, framework)
         );
         CREATE TABLE IF NOT EXISTS step_results (
            node_id TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
            step INTEGER NOT NULL,
            notes TEXT NOT NULL,
            content TEXT NOT NULL,
            accepted INTEGER NOT NULL DEFAULT 0,
            updated_at INTEGER NOT NULL,
            PRIMARY KEY (node_id, step)
         );
         CREATE TABLE IF NOT EXISTS founder_profile (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            data TEXT NOT NULL
         );",
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS research_jobs (
            id TEXT PRIMARY KEY,
            node_id TEXT NOT NULL,
            job_type TEXT NOT NULL,
            status TEXT NOT NULL,
            result_json TEXT,
            error_message TEXT,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            FOREIGN KEY(node_id) REFERENCES nodes(id) ON DELETE CASCADE
        )",
        [],
    )?;

    // Earlier versions stored every AI answer here and never read one back.
    conn.execute("DROP TABLE IF EXISTS llm_cache", [])?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS node_embeddings (
            node_id TEXT PRIMARY KEY,
            content_hash TEXT NOT NULL,
            embedding TEXT NOT NULL,
            model TEXT NOT NULL,
            dimensions INTEGER NOT NULL,
            created_at INTEGER NOT NULL,
            FOREIGN KEY(node_id) REFERENCES nodes(id) ON DELETE CASCADE
        )",
        [],
    )?;

    repair_parents(conn)
}

/// Older versions drew a connection without moving the niche, so the lines on the map and the tree
/// could disagree. Where only one line leads to a niche, that line is the parent.
fn repair_parents(conn: &Connection) -> SqliteResult<()> {
    conn.execute(
        "DELETE FROM edges WHERE source_id = target_id OR rowid NOT IN
            (SELECT MIN(rowid) FROM edges GROUP BY source_id, target_id)",
        [],
    )?;
    let wrong: Vec<(String, String)> = conn
        .prepare(
            "SELECT e.target_id, e.source_id FROM edges e JOIN nodes n ON n.id = e.target_id
             WHERE n.parent_id IS NOT e.source_id
               AND (SELECT COUNT(*) FROM edges o WHERE o.target_id = e.target_id) = 1",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<SqliteResult<_>>()?;
    for (child, parent) in wrong {
        if !above(conn, &parent)?.iter().any(|(id, _)| *id == child) {
            conn.execute("UPDATE nodes SET parent_id = ?1 WHERE id = ?2", [&parent, &child])?;
        }
    }
    Ok(())
}

fn row_to_node(row: &rusqlite::Row) -> rusqlite::Result<MarketNode> {
    Ok(MarketNode {
        id: row.get(0)?,
        label: row.get(1)?,
        level: row.get(2)?,
        color: row.get(3)?,
        markdown: row.get(4)?,
        tags: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or_default(),
        pain_points: serde_json::from_str(&row.get::<_, String>(6)?).unwrap_or_default(),
        audiences: serde_json::from_str(&row.get::<_, String>(7)?).unwrap_or_default(),
        market_size: row.get(8)?,
        competition: row.get(9)?,
        validation_score: row.get(10)?,
        parent_id: row.get(11)?,
        research_status: row.get(12)?,
        x: row.get(13)?,
        y: row.get(14)?,
        width: row.get(15)?,
        height: row.get(16)?,
        created_at: row.get(17)?,
        updated_at: row.get(18)?,
        fit_score: row.get("fit_score")?,
        fit_basis: row.get("fit_basis")?,
        collapsed: row.get("collapsed")?,
    })
}

pub fn get_all_nodes(conn: &Connection) -> Result<Vec<MarketNode>, String> {
    let mut stmt = conn.prepare("SELECT * FROM nodes ORDER BY created_at").map_err(|e| e.to_string())?;

    stmt.query_map([], row_to_node)
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

pub fn get_node(conn: &Connection, id: &str) -> Result<MarketNode, String> {
    conn.query_row("SELECT * FROM nodes WHERE id = ?1", [id], row_to_node).map_err(|e| e.to_string())
}

/// The AI answers late. By then its niche can be gone, or an import can have put another text in its place,
/// which gives it a new `created_at`.
pub fn still_there(conn: &Connection, id: &str, created_at: i64) -> Result<(), String> {
    match get_node(conn, id) {
        Ok(node) if node.created_at == created_at => Ok(()),
        _ => Err("The niche was deleted or replaced in the meantime, so the answer was thrown away.".into()),
    }
}

pub fn create_node(conn: &Connection, input: &CreateNodeInput) -> Result<MarketNode, String> {
    let id = new_id(conn, "node")?;
    let now = born();
    let x = input.x.unwrap_or(0.0);
    let y = input.y.unwrap_or(0.0);

    conn.execute(
        "INSERT INTO nodes (id, label, level, color, parent_id, x, y, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        rusqlite::params![&id, &input.label, &input.level, &input.color, &input.parent_id, x, y, now, now],
    )
    .map_err(|e| e.to_string())?;

    get_node(conn, &id)
}

pub fn update_node(conn: &Connection, id: &str, input: &UpdateNodeInput) -> Result<MarketNode, String> {
    let now = born();

    let mut updates = Vec::new();
    let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

    if let Some(label) = &input.label {
        updates.push("label = ?");
        params.push(Box::new(label.clone()));
    }
    if let Some(color) = &input.color {
        updates.push("color = ?");
        params.push(Box::new(color.clone()));
    }
    if let Some(collapsed) = input.collapsed {
        updates.push("collapsed = ?");
        params.push(Box::new(collapsed));
    }
    if let Some(markdown) = &input.markdown {
        updates.push("markdown = ?");
        params.push(Box::new(markdown.clone()));
    }
    if let Some(tags) = &input.tags {
        updates.push("tags = ?");
        params.push(Box::new(serde_json::to_string(tags).unwrap()));
    }
    if let Some(pain_points) = &input.pain_points {
        updates.push("pain_points = ?");
        params.push(Box::new(serde_json::to_string(pain_points).unwrap()));
    }
    if let Some(audiences) = &input.audiences {
        updates.push("audiences = ?");
        params.push(Box::new(serde_json::to_string(audiences).unwrap()));
    }
    if let Some(market_size) = &input.market_size {
        updates.push("market_size = ?");
        params.push(Box::new(market_size.clone()));
    }
    if let Some(competition) = &input.competition {
        updates.push("competition = ?");
        params.push(Box::new(competition.clone()));
    }
    if let Some(validation_score) = input.validation_score {
        updates.push("validation_score = ?");
        params.push(Box::new(validation_score));
    }
    if let Some(research_status) = &input.research_status {
        updates.push("research_status = ?");
        params.push(Box::new(research_status.clone()));
    }
    if let Some(x) = input.x {
        updates.push("x = ?");
        params.push(Box::new(x));
    }
    if let Some(y) = input.y {
        updates.push("y = ?");
        params.push(Box::new(y));
    }

    if updates.is_empty() {
        return get_node(conn, id);
    }

    updates.push("updated_at = ?");
    params.push(Box::new(now));
    params.push(Box::new(id.to_string()));

    let sql = format!("UPDATE nodes SET {} WHERE id = ?", updates.join(", "));
    let param_refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();

    conn.execute(&sql, param_refs.as_slice()).map_err(|e| e.to_string())?;

    get_node(conn, id)
}

/// Delete a node and everything under it. Edges, embeddings and results go with them.
pub fn delete_node(conn: &Connection, id: &str) -> Result<(), String> {
    conn.execute(
        "WITH RECURSIVE sub(id) AS (
            SELECT ?1 UNION SELECT n.id FROM nodes n JOIN sub ON n.parent_id = sub.id
         ) DELETE FROM nodes WHERE id IN (SELECT id FROM sub)",
        [id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// (id, label) of everything above a node, nearest first. Stops where a circle closes.
fn above(conn: &Connection, id: &str) -> SqliteResult<Vec<(String, String)>> {
    let mut parent =
        conn.prepare("SELECT p.id, p.label FROM nodes n JOIN nodes p ON p.id = n.parent_id WHERE n.id = ?1")?;
    let mut up: Vec<(String, String)> = vec![];
    let mut at = id.to_string();
    while let Some(next) = parent.query_row([&at], |r| Ok((r.get::<_, String>(0)?, r.get(1)?))).optional()? {
        if next.0 == id || up.iter().any(|(seen, _)| *seen == next.0) {
            break;
        }
        at = next.0.clone();
        up.push(next);
    }
    Ok(up)
}

/// Labels from the top of the tree down to the node's parent.
pub fn ancestors(conn: &Connection, id: &str) -> Vec<String> {
    above(conn, id).unwrap_or_default().into_iter().rev().map(|(_, label)| label).collect()
}

pub fn child_labels(conn: &Connection, id: &str) -> Result<Vec<String>, String> {
    let mut stmt = conn.prepare("SELECT label FROM nodes WHERE parent_id = ?1").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([id], |r| r.get(0)).map_err(|e| e.to_string())?;
    rows.collect::<SqliteResult<_>>().map_err(|e| e.to_string())
}

pub fn get_edges(conn: &Connection) -> Result<Vec<MarketEdge>, String> {
    let mut stmt = conn.prepare("SELECT * FROM edges").map_err(|e| e.to_string())?;

    stmt.query_map([], |row| {
        Ok(MarketEdge { id: row.get(0)?, source_id: row.get(1)?, target_id: row.get(2)?, color: row.get(3)? })
    })
    .map_err(|e| e.to_string())?
    .collect::<Result<Vec<_>, _>>()
    .map_err(|e| e.to_string())
}

/// Put target under source. A node has one parent, so any earlier link to target is replaced.
pub fn create_edge(conn: &Connection, source_id: &str, target_id: &str, color: &str) -> Result<MarketEdge, String> {
    let over = above(conn, source_id).map_err(|e| e.to_string())?;
    if source_id == target_id || over.iter().any(|(id, _)| id == target_id) {
        return Err("A niche can't be placed under itself or one of its own sub-niches.".into());
    }
    let id = format!("edge_{}_{}", source_id, target_id);

    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM edges WHERE target_id = ?1", [target_id])
        .and_then(|_| {
            tx.execute(
                "INSERT INTO edges (id, source_id, target_id, color) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![&id, source_id, target_id, color],
            )
        })
        .and_then(|_| tx.execute("UPDATE nodes SET parent_id = ?1 WHERE id = ?2", [source_id, target_id]))
        .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;

    Ok(MarketEdge { id, source_id: source_id.to_string(), target_id: target_id.to_string(), color: color.to_string() })
}

pub fn delete_edge(conn: &Connection, id: &str) -> Result<(), String> {
    // The tree is read from parent_id, so the child has to be cut loose too.
    conn.execute(
        "UPDATE nodes SET parent_id = NULL
         WHERE EXISTS (SELECT 1 FROM edges e WHERE e.id = ?1 AND e.target_id = nodes.id AND e.source_id = nodes.parent_id)",
        [id],
    )
    .map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM edges WHERE id = ?1", [id]).map_err(|e| e.to_string())?;
    Ok(())
}

/// Every word must match the start of a word in the label or notes.
pub fn search_nodes(conn: &Connection, query: &str) -> Result<Vec<MarketNode>, String> {
    // Quoted, so characters like - and : are searched for instead of read as search syntax.
    let query = query
        .split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .map(|w| format!("\"{}\"*", w.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" ");
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let mut stmt = conn
        .prepare(
            "SELECT nodes.* FROM nodes
             JOIN nodes_fts ON nodes.rowid = nodes_fts.rowid
             WHERE nodes_fts MATCH ?1
             ORDER BY bm25(nodes_fts, 0, 20, 1)", // a match in the name beats one in the text
        )
        .map_err(|e| e.to_string())?;

    stmt.query_map([query], row_to_node)
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        init_tables(&conn).unwrap();
        conn
    }

    fn seed_test_db(conn: &Connection) {
        crate::seed::seed_database(conn).unwrap();
    }

    #[test]
    fn a_long_branch_cannot_be_hung_under_itself() {
        let conn = setup_db();
        let mut ids: Vec<String> = vec![];
        for i in 0..60 {
            let parent_id = ids.last().cloned();
            let input = CreateNodeInput { label: format!("n{i}"), parent_id, ..Default::default() };
            ids.push(create_node(&conn, &input).unwrap().id);
        }
        assert!(create_edge(&conn, &ids[59], &ids[0], "#fff").is_err());
        assert_eq!(ancestors(&conn, &ids[59]).len(), 59);
        assert_eq!(ancestors(&conn, &ids[59])[0], "n0");
        let times: Vec<i64> = (0..50).map(|_| born()).collect();
        assert!(times.windows(2).all(|t| t[0] < t[1]), "two niches made in the same millisecond are still two");
        // Damaged data must not hang anything.
        conn.execute("UPDATE nodes SET parent_id = ?1 WHERE id = ?2", [&ids[59], &ids[0]]).unwrap();
        assert_eq!(ancestors(&conn, &ids[59]).len(), 59);
    }

    #[test]
    fn a_late_answer_only_counts_for_the_same_niche() {
        let conn = setup_db();
        seed_test_db(&conn);
        let born = get_node(&conn, "health").unwrap().created_at;
        update_node(&conn, "health", &UpdateNodeInput { label: Some("Mine".into()), ..Default::default() }).unwrap();
        assert!(still_there(&conn, "health", born).is_ok());
        assert!(still_there(&conn, "health", born - 1).is_err());
        delete_node(&conn, "health").unwrap();
        assert!(still_there(&conn, "health", born).is_err());
    }

    #[test]
    fn test_init_tables_creates_all_tables() {
        let conn = setup_db();
        let tables: Vec<String> = conn
            .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'nodes_fts%' ORDER BY name")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();

        assert!(tables.contains(&"nodes".to_string()));
        assert!(tables.contains(&"edges".to_string()));
        assert!(tables.contains(&"research_jobs".to_string()));
    }

    #[test]
    fn old_connections_become_the_tree() {
        let conn = setup_db();
        seed_test_db(&conn);
        // What an old version left behind: a drawn line without a parent, and a line drawn twice.
        conn.execute_batch(
            "UPDATE nodes SET parent_id = NULL WHERE id = 'health';
             INSERT INTO edges VALUES ('again', 'root', 'health', '#000');
             INSERT INTO edges VALUES ('second', 'wealth', 'relationships', '#000');",
        )
        .unwrap();
        init_tables(&conn).unwrap();
        assert_eq!(get_node(&conn, "health").unwrap().parent_id.as_deref(), Some("root"));
        // Two different lines: no way to tell which one is meant, so the known parent stays.
        assert_eq!(get_node(&conn, "relationships").unwrap().parent_id.as_deref(), Some("root"));
        assert_eq!(get_edges(&conn).unwrap().len(), 4);
    }

    #[test]
    fn test_init_tables_creates_fts() {
        let conn = setup_db();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='nodes_fts'", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn test_seed_data() {
        let conn = setup_db();
        seed_test_db(&conn);

        let nodes = get_all_nodes(&conn).unwrap();
        assert_eq!(nodes.len(), 4);

        let root = nodes.iter().find(|n| n.id == "root").unwrap();
        assert_eq!(root.label, "3 Core Markets");
        assert_eq!(root.level, "root");
        assert!(root.parent_id.is_none());

        let health = nodes.iter().find(|n| n.id == "health").unwrap();
        assert_eq!(health.level, "core-market");
        assert_eq!(health.parent_id.as_deref(), Some("root"));

        let edges = get_edges(&conn).unwrap();
        assert_eq!(edges.len(), 3);
    }

    #[test]
    fn test_seed_idempotent() {
        let conn = setup_db();
        seed_test_db(&conn);
        // Seed again — should not duplicate
        crate::seed::seed_database(&conn).unwrap();
        let nodes = get_all_nodes(&conn).unwrap();
        assert_eq!(nodes.len(), 4);
    }

    #[test]
    fn test_create_node() {
        let conn = setup_db();
        let input = CreateNodeInput {
            label: "Test Niche".to_string(),
            level: "niche".to_string(),
            color: "#FF0000".to_string(),
            parent_id: None,
            x: Some(100.0),
            y: Some(200.0),
        };

        let node = create_node(&conn, &input).unwrap();
        assert!(node.id.starts_with("node_"));
        assert_eq!(node.label, "Test Niche");
        assert_eq!(node.level, "niche");
        assert_eq!(node.color, "#FF0000");
        assert_eq!(node.x, 100.0);
        assert_eq!(node.y, 200.0);
        assert_eq!(node.research_status, "not-started");
        assert!(node.created_at > 0);
    }

    #[test]
    fn test_create_node_default_position() {
        let conn = setup_db();
        let input = CreateNodeInput {
            label: "Default".to_string(),
            level: "niche".to_string(),
            color: "#000".to_string(),
            parent_id: None,
            x: None,
            y: None,
        };

        let node = create_node(&conn, &input).unwrap();
        assert_eq!(node.x, 0.0);
        assert_eq!(node.y, 0.0);
    }

    #[test]
    fn test_update_node_partial() {
        let conn = setup_db();
        let input = CreateNodeInput {
            label: "Original".to_string(),
            level: "niche".to_string(),
            color: "#000".to_string(),
            parent_id: None,
            x: None,
            y: None,
        };
        let node = create_node(&conn, &input).unwrap();

        let update = UpdateNodeInput {
            label: Some("Updated".to_string()),
            markdown: Some("# Hello".to_string()),
            validation_score: Some(75.0),
            ..Default::default()
        };

        let updated = update_node(&conn, &node.id, &update).unwrap();
        assert_eq!(updated.label, "Updated");
        assert_eq!(updated.markdown, "# Hello");
        assert_eq!(updated.validation_score, Some(75.0));
        assert_eq!(updated.color, "#000"); // unchanged
        assert!(updated.updated_at >= node.updated_at);
    }

    #[test]
    fn test_update_node_tags_and_pain_points() {
        let conn = setup_db();
        let input = CreateNodeInput {
            label: "Test".to_string(),
            level: "niche".to_string(),
            color: "#000".to_string(),
            parent_id: None,
            x: None,
            y: None,
        };
        let node = create_node(&conn, &input).unwrap();

        let update = UpdateNodeInput {
            tags: Some(vec!["wellness".to_string(), "diet".to_string()]),
            pain_points: Some(vec!["Too expensive".to_string()]),
            audiences: Some(vec!["Gen Z".to_string()]),
            ..Default::default()
        };

        let updated = update_node(&conn, &node.id, &update).unwrap();
        assert_eq!(updated.tags, vec!["wellness", "diet"]);
        assert_eq!(updated.pain_points, vec!["Too expensive"]);
        assert_eq!(updated.audiences, vec!["Gen Z"]);
    }

    #[test]
    fn test_delete_node() {
        let conn = setup_db();
        let input = CreateNodeInput {
            label: "Doomed".to_string(),
            level: "niche".to_string(),
            color: "#000".to_string(),
            parent_id: None,
            x: None,
            y: None,
        };
        let node = create_node(&conn, &input).unwrap();
        assert!(get_node(&conn, &node.id).is_ok());

        delete_node(&conn, &node.id).unwrap();
        assert!(get_node(&conn, &node.id).is_err());
    }

    #[test]
    fn test_get_node_not_found() {
        let conn = setup_db();
        let result = get_node(&conn, "nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn test_create_and_delete_edge() {
        let conn = setup_db();
        // Create two nodes first
        let n1 = create_node(
            &conn,
            &CreateNodeInput {
                label: "A".to_string(),
                level: "niche".to_string(),
                color: "#000".to_string(),
                parent_id: None,
                x: None,
                y: None,
            },
        )
        .unwrap();
        let n2 = create_node(
            &conn,
            &CreateNodeInput {
                label: "B".to_string(),
                level: "niche".to_string(),
                color: "#000".to_string(),
                parent_id: None,
                x: None,
                y: None,
            },
        )
        .unwrap();

        let edge = create_edge(&conn, &n1.id, &n2.id, "#FF0000").unwrap();
        assert!(edge.id.contains(&n1.id));
        assert_eq!(edge.source_id, n1.id);
        assert_eq!(edge.target_id, n2.id);

        let edges = get_edges(&conn).unwrap();
        assert_eq!(edges.len(), 1);

        delete_edge(&conn, &edge.id).unwrap();
        let edges = get_edges(&conn).unwrap();
        assert_eq!(edges.len(), 0);
    }

    #[test]
    fn test_fts_search() {
        let conn = setup_db();
        seed_test_db(&conn);

        let results = search_nodes(&conn, "Health").unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].label, "Health");
    }

    #[test]
    fn test_fts_search_markdown() {
        let conn = setup_db();
        seed_test_db(&conn);

        // Search for content in markdown
        let results = search_nodes(&conn, "wellbeing").unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, "health");
    }

    #[test]
    fn test_fts_search_no_results() {
        let conn = setup_db();
        seed_test_db(&conn);

        // Characters that are search syntax must not raise an error.
        for q in ["xyznonexistent", "", "  ", "&", "\"", "a-b:c (", "NOT"] {
            assert_eq!(search_nodes(&conn, q).unwrap().len(), 0, "{q}");
        }
        assert_eq!(search_nodes(&conn, "heal").unwrap().len(), 1);

        let markdown = Some("Health. Health and more health.".into());
        update_node(&conn, "wealth", &UpdateNodeInput { markdown, ..Default::default() }).unwrap();
        let ids: Vec<_> = search_nodes(&conn, "health").unwrap().into_iter().map(|n| n.id).collect();
        assert_eq!(ids, ["health", "wealth"]);
    }

    #[test]
    fn test_search_follows_edits_and_deletes() {
        let conn = setup_db();
        seed_test_db(&conn);
        update_node(&conn, "health", &UpdateNodeInput { markdown: Some("zebra".into()), ..Default::default() })
            .unwrap();
        assert_eq!(search_nodes(&conn, "zebra").unwrap().len(), 1);
        assert_eq!(search_nodes(&conn, "wellbeing").unwrap().len(), 0);
        delete_node(&conn, "health").unwrap();
        assert_eq!(search_nodes(&conn, "zebra").unwrap().len(), 0);
        init_tables(&conn).unwrap(); // opening an existing database again is safe
        assert_eq!(search_nodes(&conn, "Wealth").unwrap().len(), 1);
    }

    #[test]
    fn test_tree_moves_and_subtree_delete() {
        let conn = setup_db();
        seed_test_db(&conn);
        create_edge(&conn, "health", "wealth", "#000").unwrap();
        assert_eq!(ancestors(&conn, "wealth"), ["3 Core Markets", "Health"]);
        assert_eq!(get_edges(&conn).unwrap().iter().filter(|e| e.target_id == "wealth").count(), 1);
        assert!(create_edge(&conn, "wealth", "root", "#000").is_err());
        assert!(create_edge(&conn, "wealth", "wealth", "#000").is_err());

        delete_edge(&conn, "edge_root_relationships").unwrap();
        assert_eq!(get_node(&conn, "relationships").unwrap().parent_id, None);

        delete_node(&conn, "root").unwrap();
        let left = get_all_nodes(&conn).unwrap();
        assert_eq!(left.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["relationships"]);
    }

    #[test]
    fn test_delete_node_cascades_edges() {
        let conn = setup_db();
        seed_test_db(&conn);

        // Delete health node — should cascade edge
        let edges_before = get_edges(&conn).unwrap();
        assert_eq!(edges_before.len(), 3);

        delete_node(&conn, "health").unwrap();

        let edges_after = get_edges(&conn).unwrap();
        assert_eq!(edges_after.len(), 2);
        assert!(!edges_after.iter().any(|e| e.source_id == "health" || e.target_id == "health"));
    }
}
