use rusqlite::Connection;
use serde_json::json;
use std::collections::HashSet;
use std::path::Path;
use tauri::State;

use crate::{db, evaluate, AppState};

/// Separates the user's own note from results the export adds. Hidden in Obsidian's reading view.
pub const RESULTS_MARKER: &str = "%% kervana-results %%";

/// A file name Obsidian and Windows both accept.
fn file_name(label: &str) -> String {
    let name: String = label
        .chars()
        .map(|c| if c.is_control() || r#"\/:*?"<>|#^[]"#.contains(c) { '-' } else { c })
        .collect();
    let name = name.trim_matches([' ', '.']);
    if name.is_empty() { "Untitled".into() } else { name.to_string() }
}

fn section(heading: &str, items: &[String], markdown: &str) -> String {
    let heading = format!("## {heading}");
    if items.is_empty() || markdown.lines().any(|l| l.trim() == heading) {
        return String::new();
    }
    format!("\n\n{heading}\n\n- {}", items.join("\n- "))
}

fn note(conn: &Connection, node: &db::MarketNode) -> Result<String, String> {
    let mut out = String::new();
    if !node.markdown.starts_with("---\n") && !node.tags.is_empty() {
        out.push_str(&format!("---\ntags:\n  - {}\n---\n\n", node.tags.join("\n  - ")));
    }
    if node.markdown.trim().is_empty() {
        out.push_str(&format!("# {}", node.label));
    } else {
        out.push_str(node.markdown.trim_end());
    }
    out.push_str(&section("Pain Points", &node.pain_points, &node.markdown));
    out.push_str(&section("Target Audiences", &node.audiences, &node.markdown));
    let results = evaluate::report(conn, &node.id)?;
    if !results.is_empty() {
        out.push_str(&format!("\n\n{RESULTS_MARKER}\n\n{results}"));
    }
    out.push('\n');
    Ok(out)
}

/// Write the whole map into a new folder in the vault: one note per niche plus a canvas.
/// Always a new folder, so notes already in the vault are never touched.
#[tauri::command]
pub fn export_obsidian(vault_path: String, state: State<AppState>) -> Result<String, String> {
    export(&state.db.lock().unwrap(), Path::new(&vault_path))
}

fn export(conn: &Connection, vault: &Path) -> Result<String, String> {
    if !vault.is_dir() {
        return Err(format!("There is no folder at {}", vault.display()));
    }
    let folder = format!("Kervana Export {}", chrono::Local::now().format("%Y-%m-%d %H%M%S"));
    let dir = vault.join(&folder);
    std::fs::create_dir(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let write = |name: &str, text: String| {
        std::fs::write(dir.join(name), text).map_err(|e| format!("Could not write {name}: {e}"))
    };

    let mut used = HashSet::new();
    let mut canvas_nodes = Vec::new();
    for node in db::get_all_nodes(conn)? {
        let base = file_name(&node.label);
        let mut name = base.clone();
        let mut n = 2;
        // Lower case, because Windows and macOS treat "Yoga" and "yoga" as the same file.
        while !used.insert(name.to_lowercase()) {
            name = format!("{base} {n}");
            n += 1;
        }
        write(&format!("{name}.md"), note(conn, &node)?)?;
        canvas_nodes.push(json!({
            "id": node.id, "type": "file", "file": format!("{folder}/{name}.md"),
            "x": node.x.round(), "y": node.y.round(), "width": node.width, "height": node.height, "color": node.color,
        }));
    }
    let edges: Vec<_> = db::get_edges(conn)?
        .iter()
        .map(|e| json!({ "id": e.id, "fromNode": e.source_id, "fromSide": "bottom", "toNode": e.target_id, "toSide": "top", "color": e.color }))
        .collect();
    let canvas = json!({ "nodes": canvas_nodes, "edges": edges });
    write("Market Map.canvas", serde_json::to_string_pretty(&canvas).map_err(|e| e.to_string())?)?;
    Ok(dir.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_can_be_imported_again() {
        let conn = Connection::open_in_memory().unwrap();
        db::init_tables(&conn).unwrap();
        crate::seed::seed_database(&conn).unwrap();
        let input = |label: &str| db::CreateNodeInput {
            label: label.into(), level: "niche".into(), color: "#123456".into(), parent_id: None, x: None, y: None,
        };
        let a = db::create_node(&conn, &input("A/B: test?")).unwrap();
        db::create_node(&conn, &input("a-b- TEST-")).unwrap(); // same file name on Windows
        db::update_node(&conn, &a.id, &db::UpdateNodeInput {
            pain_points: Some(vec!["Slow".into()]), tags: Some(vec!["t".into()]), ..Default::default()
        }).unwrap();

        let vault = std::env::temp_dir().join(db::new_id(&conn, "kervana_test").unwrap());
        std::fs::create_dir(&vault).unwrap();
        let dir = export(&conn, &vault).unwrap();
        let canvas = std::fs::read_to_string(Path::new(&dir).join("Market Map.canvas")).unwrap();
        let before = db::get_all_nodes(&conn).unwrap();
        let result = crate::import::import(&conn, &canvas, &vault, true).unwrap();
        std::fs::remove_dir_all(&vault).unwrap();

        assert_eq!((result.nodes_imported, result.files_read), (before.len(), before.len()));
        assert!(result.errors.is_empty());
        let back = db::get_node(&conn, &a.id).unwrap();
        assert_eq!((back.pain_points, back.tags, back.color.as_str()), (vec!["Slow".to_string()], vec!["t".to_string()], "#123456"));
        assert_eq!(db::get_node(&conn, "health").unwrap().parent_id.as_deref(), Some("root"));
        assert!(export(&conn, Path::new("/no/such/folder")).is_err());
    }
}
