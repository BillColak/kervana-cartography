use rusqlite::Connection;
use serde_json::json;
use std::collections::HashSet;
use std::path::Path;

use crate::import::{parse_bullets, parse_tags};
use crate::{db, evaluate};

/// Separates the user's own note from results the export adds. Hidden in Obsidian's reading view.
const RESULTS_START: &str = "%% kervana-results %%";
const RESULTS_END: &str = "%% kervana-results-end %%";

/// The note without the results, which already live in the database. What the user wrote below them stays.
/// Notes exported before there was an end mark lose everything from the start mark on.
pub fn without_results(markdown: &str) -> String {
    let Some((above, rest)) = markdown.split_once(RESULTS_START) else {
        return markdown.to_string();
    };
    let below = rest.split_once(RESULTS_END).map_or("", |(_, below)| below.trim_end());
    // Only the empty lines go. Spaces at the start of a line mean something in Markdown.
    let below = below.trim_start_matches('\n');
    let above = above.trim_end();
    if below.is_empty() { above.to_string() } else { format!("{above}\n\n{below}") }
}

/// A file name Obsidian and Windows both accept.
fn file_name(label: &str) -> String {
    const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"]; // Windows devices, plus com1-9 and lpt1-9
    let name: String = label
        .chars()
        .take(80)
        .map(|c| if c.is_control() || r#"\/:*?"<>|#^[]"#.contains(c) { '-' } else { c })
        .collect();
    let name = name.trim_matches([' ', '.']);
    let stem = name.split('.').next().unwrap_or("").trim().to_lowercase();
    let port = stem.strip_prefix("com").or(stem.strip_prefix("lpt")).is_some_and(|n| n.len() == 1 && n != "0");
    if name.is_empty() {
        "Untitled".into()
    } else if RESERVED.contains(&stem.as_str()) || port {
        format!("_{name}")
    } else {
        name.to_string()
    }
}

/// Add the items the text doesn't list yet, under their heading when it is already there.
fn with_items(markdown: &str, heading: &str, items: &[String]) -> String {
    let have = parse_bullets(markdown, heading);
    let missing: Vec<_> = items.iter().filter(|i| !have.contains(i)).map(|i| format!("- {i}")).collect();
    if missing.is_empty() {
        return markdown.to_string();
    }
    let mut lines: Vec<&str> = markdown.lines().collect();
    let is_heading = |l: &&str| l.strip_prefix("## ").is_some_and(|h| h.trim().eq_ignore_ascii_case(heading));
    let Some(start) = lines.iter().position(is_heading) else {
        return format!("{}\n\n## {heading}\n\n{}", markdown.trim_end(), missing.join("\n"));
    };
    let end = lines[start + 1..]
        .iter()
        .position(|l| l.starts_with("## ") || l.starts_with("# "))
        .map_or(lines.len(), |n| start + 1 + n);
    let last = (start..end).rev().find(|&i| !lines[i].trim().is_empty()).unwrap_or(start);
    // A list needs an empty line above it, unless it carries on from one.
    let added = missing.join("\n");
    let added = if lines[last].trim_start().starts_with("- ") { added } else { format!("\n{added}") };
    lines.insert(last + 1, &added);
    lines.join("\n")
}

/// The note with exactly these tags in its properties.
fn with_tags(markdown: &str, tags: &[String]) -> String {
    if parse_tags(markdown) == tags {
        return markdown.to_string();
    }
    let list = if tags.is_empty() { String::new() } else { format!("tags:\n  - {}\n", tags.join("\n  - ")) };
    let head = markdown.strip_prefix("---\n").and_then(|rest| rest.split_once("\n---"));
    let Some((head, body)) = head else {
        return format!("---\n{list}---\n\n{markdown}");
    };
    let mut in_tags = false;
    let other: String = head
        .lines()
        .filter(|l| {
            in_tags = l.starts_with("tags:") || (in_tags && l.trim_start().starts_with("- "));
            !in_tags
        })
        .map(|l| format!("{l}\n"))
        .collect();
    format!("---\n{list}{other}---{body}")
}

fn note(conn: &Connection, node: &db::MarketNode) -> Result<String, String> {
    let mut out = if node.markdown.trim().is_empty() {
        format!("# {}", node.label)
    } else {
        node.markdown.trim_end().to_string()
    };
    out = with_tags(&out, &node.tags);
    out = with_items(&out, "Pain Points", &node.pain_points);
    out = with_items(&out, "Target Audiences", &node.audiences);
    let results = evaluate::report(conn, &node.id)?;
    if !results.is_empty() {
        out.push_str(&format!("\n\n{RESULTS_START}\n\n{results}\n\n{RESULTS_END}"));
    }
    out.push('\n');
    Ok(out)
}

/// Write the whole map into a new folder in the vault: one note per niche plus a canvas.
/// Always a new folder, so notes already in the vault are never touched.
pub fn export(conn: &Connection, vault: &Path) -> Result<String, String> {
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
            // A file name can't hold every name, and gets a number when it is taken.
            "kervana": { "label": node.label, "file": format!("{name}.md") },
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
            label: label.into(),
            level: "niche".into(),
            color: "#123456".into(),
            parent_id: None,
            x: None,
            y: None,
        };
        let a = db::create_node(&conn, &input("A/B: test?")).unwrap();
        db::create_node(&conn, &input("a-b- TEST-")).unwrap(); // same file name on Windows
        db::update_node(
            &conn,
            &a.id,
            &db::UpdateNodeInput {
                pain_points: Some(vec!["Slow".into()]),
                tags: Some(vec!["t".into()]),
                ..Default::default()
            },
        )
        .unwrap();

        db::update_node(
            &conn,
            "wealth",
            &db::UpdateNodeInput {
                markdown: Some(
                    "---\ntags: [old]\nkind: x\n---\n\n## Pain Points\n\n- **Known** one\n\n## Notes\n\nText".into(),
                ),
                tags: Some(vec!["old".into(), "new".into()]),
                pain_points: Some(vec!["Known one".into(), "Added in the app".into()]),
                ..Default::default()
            },
        )
        .unwrap();
        conn.execute(
            "INSERT INTO step_results (node_id, step, notes, content, accepted, updated_at) VALUES ('wealth', 1, '', 'My plan', 1, 0)", [],
        ).unwrap();

        let vault = std::env::temp_dir().join(db::new_id(&conn, "kervana_test").unwrap());
        std::fs::create_dir(&vault).unwrap();
        let dir = export(&conn, &vault).unwrap();
        let canvas = std::fs::read_to_string(Path::new(&dir).join("Market Map.canvas")).unwrap();
        // Written in Obsidian, below the results.
        let file = Path::new(&dir).join("Wealth.md");
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, format!("{text}\n    let code;\n\nMy later thought\n")).unwrap();
        // Renamed in Obsidian, so the new name counts.
        std::fs::rename(Path::new(&dir).join("Health.md"), Path::new(&dir).join("Health 2027.md")).unwrap();
        let canvas = canvas.replace("/Health.md", "/Health 2027.md");
        let before = db::get_all_nodes(&conn).unwrap();
        db::create_node(&conn, &input("Made after the export")).unwrap();
        let result = crate::import::import(&conn, &canvas, &vault, true).unwrap();
        std::fs::remove_dir_all(&vault).unwrap();

        assert_eq!((result.nodes_imported, result.files_read), (before.len(), before.len()));
        assert!(result.errors.is_empty());
        let back = db::get_node(&conn, &a.id).unwrap();
        assert_eq!(back.label, "A/B: test?");
        assert!(db::get_all_nodes(&conn).unwrap().iter().any(|n| n.label == "a-b- TEST-"));
        assert_eq!(
            (back.pain_points, back.tags, back.color.as_str()),
            (vec!["Slow".to_string()], vec!["t".to_string()], "#123456")
        );
        let health = db::get_node(&conn, "health").unwrap();
        assert_eq!((health.label.as_str(), health.parent_id.as_deref()), ("Health 2027", Some("root")));
        assert!(export(&conn, Path::new("/no/such/folder")).is_err());

        assert_eq!(db::get_all_nodes(&conn).unwrap().len(), before.len());
        let wealth = db::get_node(&conn, "wealth").unwrap();
        assert_eq!(wealth.pain_points, ["Known one", "Added in the app"]);
        assert_eq!(wealth.tags, ["old", "new"]);
        assert!(
            wealth.markdown.contains("kind: x")
                && wealth.markdown.ends_with("## Notes\n\nText\n\n    let code;\n\nMy later thought")
        );
        // A canvas can't hold the plan, so replacing the map must not delete it.
        assert!(evaluate::report(&conn, "wealth").unwrap().contains("My plan"));
    }

    #[test]
    fn file_names_work_on_windows() {
        assert_eq!(file_name("CON"), "_CON");
        assert_eq!(file_name("com1.md"), "_com1.md");
        assert_eq!(file_name("Comics"), "Comics");
        assert_eq!(file_name(&"x".repeat(500)).len(), 80);
        assert_eq!(file_name("..."), "Untitled");
    }
}
