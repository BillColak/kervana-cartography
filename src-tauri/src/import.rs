use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use tauri::State;

use crate::{db, export, AppState};

/// Obsidian canvas node format
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct ObsidianNode {
    id: String,
    #[serde(rename = "type")]
    node_type: String,
    file: Option<String>,
    text: Option<String>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    color: Option<String>,
}

/// Obsidian canvas edge format
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct ObsidianEdge {
    id: String,
    from_node: String,
    to_node: String,
}

/// Obsidian canvas file format
#[derive(Debug, Deserialize)]
struct ObsidianCanvas {
    nodes: Vec<ObsidianNode>,
    edges: Vec<ObsidianEdge>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub nodes_imported: usize,
    pub edges_imported: usize,
    pub files_read: usize,
    pub already_present: usize,
    pub errors: Vec<String>,
}

/// Map Obsidian color codes to hex colors
fn obsidian_color_to_hex(color: &str) -> &str {
    match color {
        "1" => "#EF4444", // red
        "2" => "#F97316", // orange
        "3" => "#EAB308", // yellow
        // The market vault uses 4, 5 and 6 for Health, Wealth and the root.
        "4" => "#06B6D4", // cyan
        "5" => "#A855F7", // purple
        hex if hex.starts_with('#') => hex,
        _ => "#6B7280", // gray
    }
}

/// Determine node level based on depth in the tree
fn determine_level(depth: usize) -> &'static str {
    match depth {
        0 => "root",
        1 => "core-market",
        2 => "submarket",
        3 => "niche",
        _ => "sub-niche",
    }
}

/// Read markdown content from a file path relative to vault root
fn read_markdown(vault_path: &Path, file_path: &str) -> Option<String> {
    let full_path = vault_path.join(file_path);
    std::fs::read_to_string(&full_path).ok()
}

/// Values of the `tags` property at the top of a note, as a list or on one line.
fn parse_tags(markdown: &str) -> Vec<String> {
    let mut lines = markdown.lines();
    if lines.next().map(str::trim) != Some("---") {
        return Vec::new();
    }
    let mut tags = Vec::new();
    let mut inside = false;
    for line in lines.take_while(|l| l.trim() != "---") {
        if let Some(rest) = line.strip_prefix("tags:") {
            inside = true;
            tags.extend(rest.trim_matches([' ', '[', ']']).split(',').map(clean));
        } else if inside && line.trim_start().starts_with("- ") {
            tags.push(clean(line.trim_start().trim_start_matches("- ")));
        } else {
            inside = false;
        }
    }
    tags.retain(|t| !t.is_empty());
    tags
}

fn clean(s: &str) -> String {
    s.replace("**", "").trim().trim_matches('"').trim().to_string()
}

/// Top-level bullets under a `## heading`.
fn parse_bullets(markdown: &str, heading: &str) -> Vec<String> {
    markdown
        .lines()
        .skip_while(|l| !l.strip_prefix("## ").is_some_and(|h| h.trim().eq_ignore_ascii_case(heading)))
        .skip(1)
        .take_while(|l| !l.starts_with("## ") && !l.starts_with("# "))
        .filter_map(|l| l.strip_prefix("- "))
        .map(clean)
        .filter(|s| !s.is_empty())
        .collect()
}

/// Extract label from file path (filename without extension)
fn label_from_file(file_path: &str) -> String {
    Path::new(file_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Untitled")
        .to_string()
}

/// Build depth map from edges
fn build_depth_map(edges: &[ObsidianEdge], root_ids: &[String]) -> HashMap<String, usize> {
    let mut depths: HashMap<String, usize> = HashMap::new();
    let mut children_map: HashMap<String, Vec<String>> = HashMap::new();

    for edge in edges {
        children_map
            .entry(edge.from_node.clone())
            .or_default()
            .push(edge.to_node.clone());
    }

    // BFS from roots
    let mut queue: VecDeque<(String, usize)> = root_ids.iter().map(|id| (id.clone(), 0)).collect();

    while let Some((node_id, depth)) = queue.pop_front() {
        if depths.contains_key(&node_id) {
            continue;
        }
        depths.insert(node_id.clone(), depth);

        if let Some(children) = children_map.get(&node_id) {
            for child in children {
                if !depths.contains_key(child) {
                    queue.push_back((child.clone(), depth + 1));
                }
            }
        }
    }

    depths
}

/// Find parent of each node from edges
fn build_parent_map(edges: &[ObsidianEdge]) -> HashMap<String, String> {
    let mut parents = HashMap::new();
    for edge in edges {
        parents.insert(edge.to_node.clone(), edge.from_node.clone());
    }
    parents
}

/// Copy a canvas and its notes into the app. Node ids are kept, so importing the same canvas again
/// only adds what is new and leaves work done in the app alone. `clear_existing` starts over.
#[tauri::command]
pub fn import_obsidian_canvas(
    canvas_path: String,
    vault_path: String,
    clear_existing: bool,
    state: State<AppState>,
) -> Result<ImportResult, String> {
    let content = std::fs::read_to_string(&canvas_path).map_err(|e| format!("Failed to read canvas file: {e}"))?;
    import(&state.db.lock().unwrap(), &content, Path::new(&vault_path), clear_existing)
}

pub fn import(conn: &Connection, canvas: &str, vault: &Path, clear_existing: bool) -> Result<ImportResult, String> {
    let mut canvas: ObsidianCanvas =
        serde_json::from_str(canvas).map_err(|e| format!("Failed to parse canvas JSON: {e}"))?;
    // Groups and web links aren't niches.
    canvas.nodes.retain(|n| n.file.is_some() || n.text.is_some());
    if canvas.nodes.is_empty() {
        return Err("There are no notes in this canvas.".into());
    }
    let ids: HashSet<&str> = canvas.nodes.iter().map(|n| n.id.as_str()).collect();
    canvas.edges.retain(|e| ids.contains(e.from_node.as_str()) && ids.contains(e.to_node.as_str()));

    // One transaction: a failed import must not leave the old map deleted.
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    if clear_existing {
        tx.execute("DELETE FROM nodes", []).map_err(|e| e.to_string())?;
    }

    let parent_map = build_parent_map(&canvas.edges);
    let root_ids: Vec<String> =
        canvas.nodes.iter().filter(|n| !parent_map.contains_key(&n.id)).map(|n| n.id.clone()).collect();
    let depth_map = build_depth_map(&canvas.edges, &root_ids);
    let colors: HashMap<&str, &str> = canvas
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n.color.as_deref().map_or("#6B7280", obsidian_color_to_hex)))
        .collect();

    let mut result =
        ImportResult { nodes_imported: 0, edges_imported: 0, files_read: 0, already_present: 0, errors: Vec::new() };
    let mut added = HashSet::new();
    let now = db::now();

    for node in &canvas.nodes {
        if db::get_node(&tx, &node.id).is_ok() {
            result.already_present += 1;
            continue;
        }

        let (label, mut markdown) = if let Some(file) = &node.file {
            let text = read_markdown(vault, file);
            match text {
                Some(_) => result.files_read += 1,
                None => result.errors.push(format!("Could not read: {file}")),
            }
            (label_from_file(file), text.unwrap_or_default().replace("\r\n", "\n"))
        } else {
            let text = node.text.clone().unwrap_or_default();
            let label = text.lines().next().unwrap_or("").trim_start_matches('#').trim().to_string();
            (if label.is_empty() { "Untitled".to_string() } else { label }, text)
        };
        // Our own export adds results below this line; they already live in the database.
        if let Some(at) = markdown.find(export::RESULTS_MARKER) {
            markdown.truncate(markdown[..at].trim_end().len());
        }

        let pains = parse_bullets(&markdown, "Pain Points");
        let depth = depth_map.get(&node.id).copied().unwrap_or(0);
        tx.execute(
            "INSERT INTO nodes (id, label, level, color, markdown, tags, pain_points, audiences, research_status,
                                parent_id, x, y, width, height, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?15)",
            rusqlite::params![
                node.id,
                label,
                determine_level(depth),
                colors[node.id.as_str()],
                markdown,
                serde_json::json!(parse_tags(&markdown)).to_string(),
                serde_json::json!(pains).to_string(),
                serde_json::json!(parse_bullets(&markdown, "Target Audiences")).to_string(),
                if pains.is_empty() { "not-started" } else { "in-progress" },
                parent_map.get(&node.id),
                node.x, node.y, node.width, node.height,
                now,
            ],
        )
        .map_err(|e| format!("Failed to import '{label}': {e}"))?;
        added.insert(node.id.as_str());
        result.nodes_imported += 1;
    }

    // One edge per child, matching parent_id.
    for (child, parent) in parent_map.iter().filter(|(child, _)| added.contains(child.as_str())) {
        tx.execute(
            "INSERT INTO edges (id, source_id, target_id, color) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![format!("edge_{parent}_{child}"), parent, child, colors[parent.as_str()]],
        )
        .map_err(|e| e.to_string())?;
        result.edges_imported += 1;
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_obsidian_color_mapping() {
        assert_eq!(obsidian_color_to_hex("1"), "#EF4444");
        assert_eq!(obsidian_color_to_hex("4"), "#06B6D4");
        assert_eq!(obsidian_color_to_hex("6"), "#6B7280");
        assert_eq!(obsidian_color_to_hex("#123456"), "#123456");
        assert_eq!(obsidian_color_to_hex("99"), "#6B7280");
    }

    #[test]
    fn test_determine_level() {
        assert_eq!(determine_level(0), "root");
        assert_eq!(determine_level(1), "core-market");
        assert_eq!(determine_level(2), "submarket");
        assert_eq!(determine_level(3), "niche");
        assert_eq!(determine_level(4), "sub-niche");
        assert_eq!(determine_level(10), "sub-niche");
    }

    #[test]
    fn test_label_from_file() {
        assert_eq!(label_from_file("path/to/Health.md"), "Health");
        assert_eq!(label_from_file("Sleep Optimization.md"), "Sleep Optimization");
        assert_eq!(label_from_file("file"), "file");
    }

    #[test]
    fn test_build_parent_map() {
        let edges = vec![
            ObsidianEdge { id: "e1".into(), from_node: "root".into(), to_node: "child1".into() },
            ObsidianEdge { id: "e2".into(), from_node: "root".into(), to_node: "child2".into() },
            ObsidianEdge { id: "e3".into(), from_node: "child1".into(), to_node: "grandchild".into() },
        ];
        let parents = build_parent_map(&edges);
        assert_eq!(parents.get("child1").unwrap(), "root");
        assert_eq!(parents.get("child2").unwrap(), "root");
        assert_eq!(parents.get("grandchild").unwrap(), "child1");
        assert!(parents.get("root").is_none());
    }

    #[test]
    fn test_build_depth_map() {
        let edges = vec![
            ObsidianEdge { id: "e1".into(), from_node: "root".into(), to_node: "child".into() },
            ObsidianEdge { id: "e2".into(), from_node: "child".into(), to_node: "grandchild".into() },
        ];
        let depths = build_depth_map(&edges, &["root".to_string()]);
        assert_eq!(depths.get("root"), Some(&0));
        assert_eq!(depths.get("child"), Some(&1));
        assert_eq!(depths.get("grandchild"), Some(&2));
    }

    #[test]
    fn test_parse_note_sections() {
        let note = "---\ntags:\n  - health\n  - niche\naliases: x\n---\n\n# T\n\n## Pain Points\n\n- **Cost** - too dear\n  - nested\n-\n\n## Target Audiences\n- Parents\n";
        assert_eq!(parse_tags(note), ["health", "niche"]);
        assert_eq!(parse_tags("---\ntags: [a, b]\n---"), ["a", "b"]);
        assert!(parse_tags("no frontmatter\ntags: x").is_empty());
        assert_eq!(parse_bullets(note, "Pain Points"), ["Cost - too dear"]);
        assert_eq!(parse_bullets(note, "Target Audiences"), ["Parents"]);
        assert!(parse_bullets(note, "Notes").is_empty());
    }

    #[test]
    fn test_importing_twice_keeps_work_done_in_the_app() {
        let conn = Connection::open_in_memory().unwrap();
        db::init_tables(&conn).unwrap();
        let canvas = |extra: &str| format!(
            r##"{{"nodes":[{{"id":"a","type":"text","text":"# Top","x":0,"y":0,"width":1,"height":1,"color":"4"}},
               {{"id":"g","type":"group","x":0,"y":0,"width":1,"height":1}},
               {{"id":"b","type":"text","text":"Kid","x":0,"y":0,"width":1,"height":1}}{extra}],
               "edges":[{{"id":"e","fromNode":"a","toNode":"b"}},{{"id":"f","fromNode":"a","toNode":"c"}}]}}"##
        );
        let vault = Path::new(".");
        let first = import(&conn, &canvas(""), vault, false).unwrap();
        assert_eq!((first.nodes_imported, first.edges_imported), (2, 1));
        assert_eq!(db::get_node(&conn, "a").unwrap().label, "Top");
        assert_eq!(db::get_node(&conn, "b").unwrap().level, "core-market");

        db::update_node(&conn, "b", &db::UpdateNodeInput { markdown: Some("mine".into()), ..Default::default() }).unwrap();
        let more = r#",{"id":"c","type":"text","text":"New","x":0,"y":0,"width":1,"height":1}"#;
        let second = import(&conn, &canvas(more), vault, false).unwrap();
        assert_eq!((second.nodes_imported, second.already_present), (1, 2));
        assert_eq!(db::get_node(&conn, "b").unwrap().markdown, "mine");

        // Nothing is lost when the file is no good, even in replace mode.
        assert!(import(&conn, r#"{"nodes":[],"edges":[]}"#, vault, true).is_err());
        assert_eq!(db::get_all_nodes(&conn).unwrap().len(), 3);
        import(&conn, &canvas(""), vault, true).unwrap();
        assert_eq!(db::get_node(&conn, "b").unwrap().markdown, "Kid");
    }

    #[test]
    fn test_parse_obsidian_canvas() {
        let json = r#"{
            "nodes": [
                {"id": "root", "type": "file", "file": "test/Root.md", "x": 0, "y": 0, "width": 200, "height": 100, "color": "6"},
                {"id": "child", "type": "text", "text": "A text node", "x": 100, "y": 200, "width": 150, "height": 80}
            ],
            "edges": [
                {"id": "e1", "fromNode": "root", "toNode": "child"}
            ]
        }"#;

        let canvas: ObsidianCanvas = serde_json::from_str(json).unwrap();
        assert_eq!(canvas.nodes.len(), 2);
        assert_eq!(canvas.edges.len(), 1);
        assert_eq!(canvas.nodes[0].file.as_deref(), Some("test/Root.md"));
        assert_eq!(canvas.nodes[1].text.as_deref(), Some("A text node"));
        assert_eq!(canvas.edges[0].from_node, "root");
    }
}
