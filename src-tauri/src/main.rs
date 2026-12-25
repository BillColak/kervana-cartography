// Prevents additional console window on Windows in release
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
pub mod db;
mod evaluate;
mod export;
mod import;
pub mod seed;

use rusqlite::Connection;
use std::path::Path;
use std::sync::Mutex;
use tauri::{Manager, State};

use db::{CreateNodeInput, MarketEdge, MarketNode, UpdateNodeInput};

pub struct AppState {
    pub db: Mutex<Connection>,
}

/// Open the database in the app's data folder. KERVANA_DB points it at another file for testing.
fn init_database(data_dir: &Path) -> Result<Connection, Box<dyn std::error::Error>> {
    let path = match std::env::var_os("KERVANA_DB") {
        Some(p) => std::path::PathBuf::from(p),
        None => {
            std::fs::create_dir_all(data_dir)?;
            let path = data_dir.join("kervana.db");
            // It used to live wherever the app was started from, so it is only found when started from there
            // again. Copy, so the old one stays as a backup.
            let legacy = Path::new("kervana.db");
            if !path.exists() && legacy.exists() {
                std::fs::copy(legacy, &path)?;
            }
            path
        }
    };
    println!("Database: {}", path.display());
    let conn = Connection::open(path)?;
    db::init_tables(&conn)?;
    seed::seed_database(&conn)?;
    evaluate::refresh_scores(&conn)?;
    Ok(conn)
}

#[tauri::command]
fn get_all_nodes(state: State<AppState>) -> Result<Vec<MarketNode>, String> {
    let conn = state.db.lock().unwrap();
    db::get_all_nodes(&conn)
}

#[tauri::command]
fn get_node(id: String, state: State<AppState>) -> Result<MarketNode, String> {
    let conn = state.db.lock().unwrap();
    db::get_node(&conn, &id)
}

#[tauri::command]
fn create_node(input: CreateNodeInput, state: State<AppState>) -> Result<MarketNode, String> {
    let conn = state.db.lock().unwrap();
    db::create_node(&conn, &input)
}

#[tauri::command]
fn update_node(id: String, input: UpdateNodeInput, state: State<AppState>) -> Result<MarketNode, String> {
    let conn = state.db.lock().unwrap();
    db::update_node(&conn, &id, &input)
}

#[tauri::command]
fn delete_node(id: String, state: State<AppState>) -> Result<(), String> {
    let conn = state.db.lock().unwrap();
    db::delete_node(&conn, &id)
}

#[tauri::command]
fn get_edges(state: State<AppState>) -> Result<Vec<MarketEdge>, String> {
    let conn = state.db.lock().unwrap();
    db::get_edges(&conn)
}

#[tauri::command]
fn create_edge(source_id: String, target_id: String, color: String, state: State<AppState>) -> Result<MarketEdge, String> {
    let conn = state.db.lock().unwrap();
    db::create_edge(&conn, &source_id, &target_id, &color)
}

#[tauri::command]
fn delete_edge(id: String, state: State<AppState>) -> Result<(), String> {
    let conn = state.db.lock().unwrap();
    db::delete_edge(&conn, &id)
}

#[tauri::command]
fn search_nodes(query: String, state: State<AppState>) -> Result<Vec<MarketNode>, String> {
    let conn = state.db.lock().unwrap();
    db::search_nodes(&conn, &query)
}

/// Embed a node unless its text is unchanged since last time. Returns whether it did.
async fn embed(service: &ai::embeddings::EmbeddingService, node_id: &str, state: &AppState) -> Result<bool, String> {
    use ai::embeddings::*;
    let (text, hash) = {
        let conn = state.db.lock().unwrap();
        let text = node_text(&conn, &db::get_node(&conn, node_id)?);
        // The model is part of the hash: vectors from different models can't be compared.
        let hash = content_hash(&format!("{}\n{text}", service.model()));
        if get_embedding(&conn, node_id).is_some_and(|e| e.content_hash == hash) {
            return Ok(false);
        }
        (text, hash)
    };
    let embedding = service.embed(&text).await?;
    store_embedding(&state.db.lock().unwrap(), &NodeEmbedding {
        node_id: node_id.to_string(),
        content_hash: hash,
        dimensions: embedding.len(),
        embedding,
        model: service.model().to_string(),
        created_at: db::now(),
    })?;
    Ok(true)
}

#[tauri::command]
async fn embed_node(node_id: String, state: State<'_, AppState>) -> Result<bool, String> {
    embed(&ai::embeddings::EmbeddingService::new()?, &node_id, &state).await
}

#[tauri::command]
async fn embed_all_nodes(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let service = ai::embeddings::EmbeddingService::new()?;
    let nodes = db::get_all_nodes(&state.db.lock().unwrap())?;
    let (mut embedded, mut skipped, mut errors) = (0, 0, 0);
    let mut last_error = None;
    for node in &nodes {
        match embed(&service, &node.id, &state).await {
            Ok(true) => embedded += 1,
            Ok(false) => skipped += 1,
            Err(e) => {
                errors += 1;
                last_error = Some(e);
            }
        }
    }
    Ok(serde_json::json!({
        "total": nodes.len(),
        "embedded": embedded,
        "skipped": skipped,
        "errors": errors,
        "lastError": last_error,
    }))
}

#[tauri::command]
fn get_embedding_status(state: State<AppState>) -> Result<serde_json::Value, String> {
    let db = state.db.lock().unwrap();
    let (embedded, total) = ai::embeddings::get_embedding_stats(&db);

    let provider_available = ai::embeddings::EmbeddingService::new().is_ok();

    Ok(serde_json::json!({
        "embeddedNodes": embedded,
        "totalNodes": total,
        "coverage": if total > 0 { (embedded as f64 / total as f64 * 100.0).round() } else { 0.0 },
        "providerAvailable": provider_available,
    }))
}

#[tauri::command]
fn find_similar_nodes(node_id: String, top_k: Option<usize>, state: State<AppState>) -> Result<Vec<serde_json::Value>, String> {
    let db = state.db.lock().unwrap();

    let node_emb = ai::embeddings::get_embedding(&db, &node_id)
        .ok_or_else(|| "Node has no embedding. Run 'Embed All' first.".to_string())?;

    let k = top_k.unwrap_or(5);
    let similar = ai::embeddings::find_similar(&db, &node_emb.embedding, &node_id, k);

    let results: Vec<serde_json::Value> = similar
        .into_iter()
        .filter_map(|(nid, score)| {
            db::get_node(&db, &nid).ok().map(|node| {
                serde_json::json!({
                    "nodeId": node.id,
                    "label": node.label,
                    "level": node.level,
                    "similarity": (score * 100.0).round() / 100.0,
                })
            })
        })
        .collect();

    Ok(results)
}

#[tauri::command]
fn get_ai_provider() -> serde_json::Value {
    let provider = ai::service::providers().first().map(|p| p.name);
    serde_json::json!({ "provider": provider, "available": provider.is_some() })
}

fn main() {
    // Load .env from project root (two levels up from src-tauri binary)
    dotenvy::dotenv().ok();

    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            // The installed app has no project folder, so its keys go next to the database.
            dotenvy::from_path(dir.join(".env")).ok();
            app.manage(AppState { db: Mutex::new(init_database(&dir)?) });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_all_nodes,
            get_node,
            create_node,
            update_node,
            delete_node,
            get_edges,
            create_edge,
            delete_edge,
            search_nodes,
            ai::research::start_research,
            ai::research::get_research_results,
            import::import_obsidian_canvas,
            export::export_obsidian,
            evaluate::get_evaluation,
            evaluate::run_framework,
            evaluate::save_framework,
            evaluate::get_founder_profile,
            evaluate::save_founder_profile,
            evaluate::get_steps,
            evaluate::save_step,
            evaluate::draft_step,
            get_ai_provider,
            embed_node,
            embed_all_nodes,
            get_embedding_status,
            find_similar_nodes
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
