use rusqlite::Connection;
use serde::de::DeserializeOwned;
use serde::Serialize;
use tauri::State;

use super::models::*;
use super::{embeddings, prompts, service};
use crate::db::{self, MarketNode, UpdateNodeInput};
use crate::AppState;

/// Notes from the most similar niches. Empty when this node hasn't been embedded.
pub fn get_rag_context(conn: &Connection, node_id: &str) -> String {
    let Some(emb) = embeddings::get_embedding(conn, node_id) else {
        return String::new();
    };
    embeddings::retrieve_context(conn, &emb.embedding, node_id, 5, 0.3)
        .iter()
        .map(|c| format!("[Relevance: {:.0}%]\n{}", c.score * 100.0, c.content))
        .collect::<Vec<_>>()
        .join("\n---\n")
}

fn build_prompts(conn: &Connection, node: &MarketNode, job_type: &str) -> Result<(String, String), String> {
    let rag = get_rag_context(conn, &node.id);
    Ok(match job_type {
        "EXPAND" => {
            let existing = db::child_labels(conn, &node.id)?;
            (
                prompts::expand_node_system(),
                prompts::expand_node_user(&node.label, &db::ancestors(conn, &node.id), &existing, &rag),
            )
        }
        "PAIN_POINTS" => (
            prompts::pain_points_system(),
            prompts::pain_points_user(&node.label, &node.markdown, &rag),
        ),
        "VALIDATE" => (
            prompts::validate_niche_system(),
            prompts::validate_niche_user_rag(&node.label, &node.pain_points, &node.audiences, &rag),
        ),
        _ => return Err(format!("Invalid job type: {job_type}. Must be EXPAND, PAIN_POINTS, or VALIDATE")),
    })
}

fn typed<T: DeserializeOwned>(value: serde_json::Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|e| format!("The AI's answer was missing something ({e}). Try again."))
}

fn to_json(value: &impl Serialize) -> Result<String, String> {
    serde_json::to_string(value).map_err(|e| e.to_string())
}

fn competition_level(intensity: f64) -> &'static str {
    match intensity {
        i if i < 0.34 => "low",
        i if i < 0.67 => "medium",
        _ => "high",
    }
}

/// Score and competition level as they are stored on the node.
fn findings(r: &ValidateResponse) -> (f64, &'static str) {
    let v = &r.validation;
    (v.final_score.clamp(0.0, 100.0).round(), competition_level(v.competition_intensity))
}

fn last_validation(conn: &Connection, node_id: &str) -> Option<(f64, &'static str)> {
    let json: String = conn
        .query_row(
            "SELECT result_json FROM research_jobs WHERE node_id = ?1 AND job_type = 'VALIDATE' AND status = 'COMPLETED'
             ORDER BY created_at DESC, rowid DESC LIMIT 1",
            [node_id],
            |r| r.get(0),
        )
        .ok()?;
    serde_json::from_str(&json).ok().map(|r| findings(&r))
}

/// Check the answer has the right shape and copy its findings onto the node.
/// Returns the cleaned JSON. Suggested sub-niches are only stored; the user picks which to add.
fn apply_result(conn: &Connection, node_id: &str, job_type: &str, text: &str) -> Result<String, String> {
    let value = service::parse_json(text)?;
    let node = db::get_node(conn, node_id)?;
    match job_type {
        "EXPAND" => to_json(&typed::<ExpandNodeResponse>(value)?),
        "PAIN_POINTS" => {
            let result: PainPointsResponse = typed(value)?;
            let mut pains = node.pain_points;
            for p in &result.pain_points {
                if !pains.iter().any(|have| have.eq_ignore_ascii_case(&p.frustration)) {
                    pains.push(p.frustration.clone());
                }
            }
            let status = if node.research_status == "complete" { "complete" } else { "in-progress" };
            db::update_node(conn, node_id, &UpdateNodeInput {
                pain_points: Some(pains),
                research_status: Some(status.into()),
                ..Default::default()
            })?;
            to_json(&result)
        }
        _ => {
            let result: ValidateResponse = typed(value)?;
            // A value that isn't the one the last run put there was set by hand, so it stays.
            let last = last_validation(conn, node_id);
            let (score, competition) = findings(&result);
            let keep_score = node.validation_score.is_some() && node.validation_score != last.map(|l| l.0);
            let keep_competition = node.competition.is_some() && node.competition.as_deref() != last.map(|l| l.1);
            db::update_node(conn, node_id, &UpdateNodeInput {
                validation_score: (!keep_score).then_some(score),
                competition: (!keep_competition).then(|| competition.into()),
                research_status: Some("complete".into()),
                ..Default::default()
            })?;
            to_json(&result)
        }
    }
}

const JOB_COLUMNS: &str = "id, node_id, job_type, status, result_json, error_message, created_at, updated_at";

fn row_to_job(row: &rusqlite::Row) -> rusqlite::Result<ResearchJob> {
    Ok(ResearchJob {
        id: row.get(0)?,
        node_id: row.get(1)?,
        job_type: row.get(2)?,
        status: row.get(3)?,
        result_json: row.get(4)?,
        error_message: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

fn save_job(conn: &Connection, node_id: &str, job_type: &str, result: &str) -> Result<ResearchJob, String> {
    let id = db::new_id(conn, "job")?;
    let now = db::now();
    conn.execute(
        "INSERT INTO research_jobs (id, node_id, job_type, status, result_json, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'COMPLETED', ?4, ?5, ?5)",
        rusqlite::params![id, node_id, job_type, result, now],
    )
    .map_err(|e| e.to_string())?;
    conn.query_row(&format!("SELECT {JOB_COLUMNS} FROM research_jobs WHERE id = ?1"), [&id], row_to_job)
        .map_err(|e| e.to_string())
}

/// Runs to the end before returning. Failures come back as errors and leave nothing behind.
#[tauri::command]
pub async fn start_research(node_id: String, job_type: String, state: State<'_, AppState>) -> Result<ResearchJob, String> {
    let (system, user) = {
        let conn = state.db.lock().unwrap();
        build_prompts(&conn, &db::get_node(&conn, &node_id)?, &job_type)?
    };
    let reply = service::chat(&system, &user, true).await?;
    let conn = state.db.lock().unwrap();
    let result = apply_result(&conn, &node_id, &job_type, &reply.text)?;
    save_job(&conn, &node_id, &job_type, &result)
}

#[tauri::command]
pub fn get_research_results(node_id: String, state: State<AppState>) -> Result<Vec<ResearchJob>, String> {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {JOB_COLUMNS} FROM research_jobs WHERE node_id = ?1 AND status = 'COMPLETED' ORDER BY created_at DESC"
        ))
        .map_err(|e| e.to_string())?;
    let rows = stmt.query_map([&node_id], row_to_job).map_err(|e| e.to_string())?;
    rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        db::init_tables(&conn).unwrap();
        crate::seed::seed_database(&conn).unwrap();
        conn
    }

    #[test]
    fn findings_land_on_the_node() {
        let conn = setup();
        let pains = r#"```json
{"pain_points":[{"frustration":"Too dear","severity":7},{"frustration":"too dear","severity":6.5}]}
```"#;
        apply_result(&conn, "health", "PAIN_POINTS", pains).unwrap();
        let node = db::get_node(&conn, "health").unwrap();
        assert_eq!(node.pain_points, ["Too dear"]);
        assert_eq!(node.research_status, "in-progress");

        let v = r#"{"validation":{"market_depth":0.5,"competition_intensity":0.8,"pain_severity":0.5,"monetization_potential":0.5,"final_score":71.6}}"#;
        apply_result(&conn, "health", "VALIDATE", v).unwrap();
        let node = db::get_node(&conn, "health").unwrap();
        assert_eq!(node.validation_score, Some(72.0));
        assert_eq!(node.competition.as_deref(), Some("high"));
        assert_eq!(node.research_status, "complete");

        // Running it again replaces its own numbers, but not one the user set.
        save_job(&conn, "health", "VALIDATE", &apply_result(&conn, "health", "VALIDATE", v).unwrap()).unwrap();
        let by_hand = UpdateNodeInput { competition: Some("low".into()), ..Default::default() };
        db::update_node(&conn, "health", &by_hand).unwrap();
        apply_result(&conn, "health", "VALIDATE", &v.replace("71.6", "40")).unwrap();
        let node = db::get_node(&conn, "health").unwrap();
        assert_eq!((node.validation_score, node.competition.as_deref()), (Some(40.0), Some("low")));
    }

    #[test]
    fn unusable_answers_change_nothing() {
        let conn = setup();
        let before = db::get_node(&conn, "health").unwrap();
        assert!(apply_result(&conn, "health", "VALIDATE", r#"{"validation":{}}"#).is_err());
        assert!(apply_result(&conn, "health", "PAIN_POINTS", "no idea").is_err());
        assert_eq!(db::get_node(&conn, "health").unwrap(), before);
    }

    #[test]
    fn jobs_are_stored() {
        let conn = setup();
        let job = save_job(&conn, "health", "EXPAND", "{}").unwrap();
        assert_eq!((job.status.as_str(), job.node_id.as_str()), ("COMPLETED", "health"));
        assert!(build_prompts(&conn, &db::get_node(&conn, "health").unwrap(), "NOPE").is_err());
    }
}
