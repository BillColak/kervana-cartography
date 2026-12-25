//! Evaluate and Execute modes: framework analyses, founder-market fit, and the 24-step plan.
//! The AI supplies the judgements; every score is computed here, so a score can always be
//! explained and changing a weight never needs new AI calls.

use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::Value;
use std::sync::{LazyLock, Mutex};

use crate::ai::{embeddings, research, service};
use crate::db;

pub const STEP_COUNT: i64 = 24;
const STEPS_WEIGHT: f64 = 10.0;

#[derive(Deserialize)]
pub struct FrameworkDef {
    pub id: String,
    pub name: String,
    /// Share of the fit score. 0 makes it a worksheet.
    pub weight: f64,
    pub question: String,
}

#[derive(Deserialize)]
pub struct StepDef {
    pub step: i64,
    pub theme: String,
    pub title: String,
    pub goal: String,
    /// What the user could already know about it.
    pub inputs: String,
    task: String,
}

pub static FRAMEWORKS: LazyLock<Vec<FrameworkDef>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/frameworks.json")).expect("frameworks.json"));
pub static STEPS: LazyLock<Vec<StepDef>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/steps.json")).expect("steps.json"));

#[derive(Debug, Clone)]
pub struct FrameworkResult {
    pub framework: String,
    pub score: f64,
    pub data: Value,
    /// Model that produced it, or "edited" once the user has changed it.
    pub model: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Evaluation {
    pub results: Vec<FrameworkResult>,
    pub fit_score: Option<f64>,
    /// How many frameworks that score rests on.
    pub fit_basis: i64,
    pub accepted_steps: i64,
}

#[derive(Debug, Clone, Default)]
pub struct StepResult {
    pub step: i64,
    pub notes: String,
    pub content: String,
    pub accepted: bool,
    pub updated_at: i64,
}

// ─── Scoring ───

fn number(v: &Value, key: &str) -> Result<f64, String> {
    v.get(key).and_then(Value::as_f64).ok_or_else(|| format!("\"{key}\" is missing or not a number"))
}

fn list<'a>(v: &'a Value, key: &str) -> Result<&'a Vec<Value>, String> {
    v.get(key).and_then(Value::as_array).ok_or_else(|| format!("\"{key}\" is missing or not a list"))
}

fn non_empty<'a>(v: &'a Value, key: &str) -> Result<&'a Vec<Value>, String> {
    let items = list(v, key)?;
    if items.is_empty() {
        return Err(format!("\"{key}\" is empty"));
    }
    Ok(items)
}

/// A 1-10 rating, held to that range whatever the model or user sent.
fn rating(v: &Value, key: &str) -> Result<f64, String> {
    Ok(number(v, key)?.clamp(1.0, 10.0))
}

fn mean_rating(items: &[Value], key: &str) -> Result<f64, String> {
    let sum: f64 = items.iter().map(|i| rating(i, key)).sum::<Result<f64, _>>()?;
    Ok(sum / items.len() as f64)
}

pub fn score(framework: &str, d: &Value) -> Result<f64, String> {
    let raw = match framework {
        // Share of the total weight that is in the founder's favour.
        "swot" => {
            let sum = |key: &str| -> Result<f64, String> { list(d, key)?.iter().map(|i| rating(i, "impact")).sum() };
            let good = sum("strengths")? + sum("opportunities")?;
            let bad = sum("weaknesses")? + sum("threats")?;
            if good + bad == 0.0 {
                return Err("there are no points in it".into());
            }
            good / (good + bad) * 100.0
        }
        // One lasting advantage is enough, so the best resource decides.
        "vrio" => {
            let mut best: f64 = 0.0;
            for r in non_empty(d, "resources")? {
                let yes = |key: &str| {
                    r.get(key)
                        .and_then(Value::as_bool)
                        .ok_or_else(|| format!("\"{key}\" is missing or not true or false"))
                };
                best = best.max(match (yes("valuable")?, yes("rare")?, yes("inimitable")?, yes("organized")?) {
                    (false, ..) => 10.0,
                    (true, false, ..) => 40.0,
                    (true, true, false, _) => 65.0,
                    (true, true, true, false) => 80.0,
                    (true, true, true, true) => 100.0,
                });
            }
            best
        }
        // Strong forces squeeze profit, so high ratings score low.
        "porters-5" => (10.0 - mean_rating(non_empty(d, "forces")?, "score")?) / 9.0 * 100.0,
        // Log scale on the obtainable slice: $10k a year scores 0, $10M scores 100.
        "tam-sam-som" => {
            let (tam, sam, som) = (number(d, "tam")?, number(d, "sam")?, number(d, "som")?);
            if som < 0.0 || sam < som || tam < sam {
                return Err("the sizes must go TAM ≥ SAM ≥ SOM ≥ 0".into());
            }
            (som.max(1.0).log10() - 4.0) / 3.0 * 100.0
        }
        // Easiest is not best: no barrier at all means no moat, so the peak is at 3 out of 10.
        "barriers" => {
            let avg = mean_rating(non_empty(d, "barriers")?, "score")?;
            if avg <= 3.0 { 70.0 + (avg - 1.0) / 2.0 * 30.0 } else { (10.0 - avg) / 7.0 * 100.0 }
        }
        // Opportunity = importance + unmet need, averaged over the three best jobs.
        "jtbd" => {
            let mut jobs = non_empty(d, "jobs")?
                .iter()
                .map(|j| {
                    let importance = rating(j, "importance")?;
                    Ok(importance + (importance - rating(j, "satisfaction")?).max(0.0))
                })
                .collect::<Result<Vec<f64>, String>>()?;
            jobs.sort_by(|a, b| b.total_cmp(a));
            jobs.truncate(3);
            jobs.iter().sum::<f64>() / jobs.len() as f64 / 19.0 * 100.0
        }
        // Average gap from the industry's curve; 6 points apart counts as fully different.
        "blue-ocean" => {
            let factors = non_empty(d, "factors")?;
            let mut gap = 0.0;
            for f in factors {
                gap += (number(f, "you")?.clamp(0.0, 10.0) - number(f, "industry")?.clamp(0.0, 10.0)).abs();
            }
            gap / factors.len() as f64 / 6.0 * 100.0
        }
        // A newcomer has little share, so growth carries most of it. 20% a year is the top.
        "bcg" => {
            (number(d, "marketGrowthPct")? / 20.0).clamp(0.0, 1.0) * 70.0
                + number(d, "relativeShare")?.clamp(0.0, 1.0) * 30.0
        }
        "lean-canvas" => {
            const BLOCKS: [&str; 9] = [
                "problem",
                "customerSegments",
                "uniqueValueProposition",
                "solution",
                "channels",
                "revenueStreams",
                "costStructure",
                "keyMetrics",
                "unfairAdvantage",
            ];
            let blocks = d.as_object().ok_or("it is not a canvas")?;
            let mut filled = 0.0;
            for value in BLOCKS.iter().filter_map(|b| blocks.get(*b)) {
                let text = value.as_str().ok_or("a block is not a text")?;
                filled += if text.trim().is_empty() { 0.0 } else { 1.0 };
            }
            filled / 9.0 * 100.0
        }
        _ => return Err(format!("Unknown framework: {framework}")),
    };
    Ok(raw.clamp(0.0, 100.0).round())
}

/// Weighted average of the frameworks finished so far. The 24 Steps are the tenth framework and
/// join once every step is accepted, so a half-written plan never drags the score down.
/// Frameworks without a weight are worksheets. Also returns how many were counted.
fn fit_score(results: &[FrameworkResult], accepted_steps: i64) -> (Option<f64>, i64) {
    let (mut total, mut weight, mut count) = (0.0, 0.0, 0);
    for r in results {
        if let Some(def) = FRAMEWORKS.iter().find(|f| f.id == r.framework && f.weight > 0.0) {
            total += def.weight * r.score;
            weight += def.weight;
            count += 1;
        }
    }
    if accepted_steps >= STEP_COUNT {
        total += STEPS_WEIGHT * 100.0;
        weight += STEPS_WEIGHT;
        count += 1;
    }
    ((weight > 0.0).then(|| (total / weight).round()), count)
}

// ─── Storage ───

fn get_results(conn: &Connection, node_id: &str) -> Result<Vec<FrameworkResult>, String> {
    let mut stmt = conn
        .prepare("SELECT framework, score, data, model, updated_at FROM framework_results WHERE node_id = ?1")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([node_id], |row| {
            Ok(FrameworkResult {
                framework: row.get(0)?,
                score: row.get(1)?,
                data: serde_json::from_str(&row.get::<_, String>(2)?).unwrap_or(Value::Null),
                model: row.get(3)?,
                updated_at: row.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

/// Everything stored about a niche. Only reads, so looking at a niche can't fail for want of disk space.
pub fn evaluation(conn: &Connection, node_id: &str) -> Result<Evaluation, String> {
    let results = get_results(conn, node_id)?;
    let accepted_steps = conn
        .query_row("SELECT COUNT(*) FROM step_results WHERE node_id = ?1 AND accepted = 1", [node_id], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    let (fit_score, fit_basis) = fit_score(&results, accepted_steps);
    Ok(Evaluation { results, fit_score, fit_basis, accepted_steps })
}

/// Brings the copy of the score on the niche up to date.
fn copy_score(conn: &Connection, node_id: &str) -> Result<Evaluation, String> {
    let e = evaluation(conn, node_id)?;
    conn.execute(
        "UPDATE nodes SET fit_score = ?1, fit_basis = ?2 WHERE id = ?3",
        rusqlite::params![e.fit_score, e.fit_basis, node_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(e)
}

/// Work out every stored score again, because an update may have changed the weights.
pub fn refresh_scores(conn: &Connection) -> Result<(), String> {
    let ids: Vec<String> = conn
        .prepare("SELECT node_id FROM framework_results UNION SELECT node_id FROM step_results")
        .and_then(|mut s| s.query_map([], |r| r.get(0))?.collect())
        .map_err(|e| e.to_string())?;
    ids.iter().try_for_each(|id| copy_score(conn, id).map(|_| ()))
}

pub fn save_result(
    conn: &Connection,
    node_id: &str,
    framework: &str,
    data: &Value,
    model: &str,
) -> Result<Evaluation, String> {
    let score = score(framework, data)?;
    // With the copy of the score, or not at all: a save that reports a failure must not have saved anything.
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO framework_results (node_id, framework, score, data, model, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(node_id, framework) DO UPDATE SET
           score = excluded.score, data = excluded.data, model = excluded.model, updated_at = excluded.updated_at",
        rusqlite::params![node_id, framework, score, data.to_string(), model, db::now()],
    )
    .map_err(|e| e.to_string())?;
    let evaluation = copy_score(&tx, node_id)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(evaluation)
}

pub fn founder(conn: &Connection) -> Result<Option<Value>, String> {
    let raw: Option<String> = conn
        .query_row("SELECT data FROM founder_profile WHERE id = 1", [], |r| r.get(0))
        .optional()
        .map_err(|e| e.to_string())?;
    Ok(raw.and_then(|s| serde_json::from_str(&s).ok()))
}

pub fn steps(conn: &Connection, node_id: &str) -> Result<Vec<StepResult>, String> {
    let mut stmt = conn
        .prepare("SELECT step, notes, content, accepted, updated_at FROM step_results WHERE node_id = ?1 ORDER BY step")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([node_id], |row| {
            Ok(StepResult {
                step: row.get(0)?,
                notes: row.get(1)?,
                content: row.get(2)?,
                accepted: row.get(3)?,
                updated_at: row.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

pub fn write_step(
    conn: &Connection,
    node_id: &str,
    step: i64,
    notes: &str,
    content: &str,
    accepted: bool,
) -> Result<(), String> {
    if !(1..=STEP_COUNT).contains(&step) {
        return Err(format!("There is no step {step}"));
    }
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO step_results (node_id, step, notes, content, accepted, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(node_id, step) DO UPDATE SET
           notes = excluded.notes, content = excluded.content, accepted = excluded.accepted, updated_at = excluded.updated_at",
        rusqlite::params![node_id, step, notes, content, accepted && !content.trim().is_empty(), db::now()],
    )
    .map_err(|e| e.to_string())?;
    copy_score(&tx, node_id)?;
    tx.commit().map_err(|e| e.to_string())
}

/// Everything decided about a niche as markdown, for the export. Empty if nothing was done yet.
pub fn report(conn: &Connection, node_id: &str) -> Result<String, String> {
    let mut out = String::new();
    let e = evaluation(conn, node_id)?;
    if let Some(fit) = e.fit_score {
        out.push_str(&format!(
            "## Evaluation\n\nFounder-market fit: {fit}/100 from {} frameworks (AI estimates, not checked facts)\n",
            e.fit_basis
        ));
    }
    for def in FRAMEWORKS.iter() {
        if let Some(r) = e.results.iter().find(|r| r.framework == def.id) {
            let summary = r.data.get("summary").and_then(Value::as_str).unwrap_or("");
            out.push_str(&format!("\n- **{}** ({}/100): {summary}", def.name, r.score));
        }
    }
    let accepted: Vec<_> = steps(conn, node_id)?.into_iter().filter(|s| s.accepted).collect();
    if !accepted.is_empty() {
        out.push_str("\n\n## 24 Steps\n");
        for s in accepted {
            let title = STEPS.iter().find(|d| d.step == s.step).map_or("", |d| d.title.as_str());
            out.push_str(&format!("\n### {}. {title}\n\n{}\n", s.step, s.content.trim()));
        }
    }
    Ok(out.trim().to_string())
}

// ─── Prompts ───

const HONESTY: &str = "You have no web access. Treat every number as your own estimate and say what it rests on. \
Never invent sources, studies, quotes or named customers. Be blunt about weak spots: a flattering analysis is useless. \
Use plain, sober words, no drama or metaphors.";

fn shape(framework: &str) -> &'static str {
    match framework {
        "swot" => {
            r#"{"strengths":[{"point":"...","impact":1-10}],"weaknesses":[same],"opportunities":[same],"threats":[same],"summary":"..."}
Strengths and weaknesses are the FOUNDER's, taken from their profile. Opportunities and threats are the MARKET's. 3-4 points each. impact = how much it matters here."#
        }
        "vrio" => {
            r#"{"resources":[{"name":"...","valuable":true|false,"rare":true|false,"inimitable":true|false,"organized":true|false,"note":"..."}],"summary":"..."}
Judge 3-5 resources the FOUNDER actually has according to their profile. Most common skills are not rare."#
        }
        "porters-5" => {
            r#"{"forces":[{"name":"Rivalry","score":1-10,"reason":"..."},{"name":"New entrants",...},{"name":"Substitutes",...},{"name":"Buyer power",...},{"name":"Supplier power",...}],"summary":"..."}
Exactly these five names. 10 = this force badly hurts profits."#
        }
        "tam-sam-som" => {
            r#"{"tam":number,"sam":number,"som":number,"method":"...","assumptions":["..."],"summary":"..."}
Yearly revenue in US dollars, plain numbers. TAM = whole market, SAM = the part this founder could serve, SOM = what they could realistically win within 3 years given their capital and time. Work bottom-up in "method"."#
        }
        "barriers" => {
            r#"{"barriers":[{"name":"Capital needed","score":1-10,"reason":"..."},{"name":"Regulation",...},{"name":"Brand loyalty",...},{"name":"Switching costs",...},{"name":"Distribution",...},{"name":"Economies of scale",...}],"summary":"..."}
Exactly these six names. 10 = nearly impossible for THIS founder to get past."#
        }
        "jtbd" => {
            r#"{"jobs":[{"job":"When..., I want to..., so I can...","kind":"functional|emotional|social","importance":1-10,"satisfaction":1-10}],"summary":"..."}
5-7 jobs. satisfaction = how well today's options already do the job."#
        }
        "blue-ocean" => {
            r#"{"factors":[{"name":"...","industry":0-10,"you":0-10,"action":"eliminate|reduce|raise|create","why":"..."}],"summary":"..."}
6-8 factors the industry competes on, plus new ones to create. Names of at most three words. industry = what rivals typically offer, you = what this founder should offer."#
        }
        "bcg" => {
            r#"{"marketGrowthPct":number,"relativeShare":0-1,"reason":"...","summary":"..."}
marketGrowthPct = estimated yearly growth in percent. relativeShare = share the founder could hold in 3 years relative to the biggest rival. For a newcomer that is usually under 0.1."#
        }
        "lean-canvas" => {
            r#"{"problem":"...","customerSegments":"...","uniqueValueProposition":"...","solution":"...","channels":"...","revenueStreams":"...","costStructure":"...","keyMetrics":"...","unfairAdvantage":"...","summary":"..."}
1-3 short lines per block. Leave unfairAdvantage as an empty string if the founder does not have one."#
        }
        _ => "",
    }
}

/// What the AI gets to know about the niche: path, notes, metadata, founder, related research.
fn niche_context(conn: &Connection, node_id: &str) -> Result<String, String> {
    let node = db::get_node(conn, node_id)?;
    let mut out = embeddings::node_text(conn, &node);
    if let Some(c) = &node.competition {
        out.push_str(&format!("\nCompetition: {c}"));
    }
    if let Some(m) = &node.market_size {
        out.push_str(&format!("\nMarket size notes: {m}"));
    }
    out.push_str("\n\n--- FOUNDER PROFILE ---\n");
    match founder(conn)? {
        Some(p) => out.push_str(&p.to_string()),
        None => out.push_str("Not filled in. Assume a solo founder with no special advantages."),
    }
    let related = research::get_rag_context(conn, node_id);
    if !related.is_empty() {
        out.push_str(&format!("\n\n--- RELATED RESEARCH FROM THIS MARKET MAP ---\n{related}"));
    }
    Ok(out)
}

fn step_prompt(conn: &Connection, node_id: &str, step: i64, notes: &str) -> Result<(String, String), String> {
    let def = STEPS.iter().find(|s| s.step == step).ok_or_else(|| format!("There is no step {step}"))?;
    let system = format!(
        "You are a co-founder helping an entrepreneur through the 24 Steps of Disciplined Entrepreneurship. \
Draft step {step} for them to edit. Write short, concrete markdown (under 500 words) with no preamble. {HONESTY}"
    );
    let mut user = niche_context(conn, node_id)?;
    for r in get_results(conn, node_id)? {
        let name = FRAMEWORKS.iter().find(|f| f.id == r.framework).map_or(r.framework.as_str(), |f| f.name.as_str());
        if let Some(s) = r.data.get("summary").and_then(Value::as_str) {
            user.push_str(&format!("\n\n[{name}, {}/100] {s}", r.score));
        }
    }
    // The context chain: only what the founder has accepted counts as decided.
    for s in steps(conn, node_id)?.iter().filter(|s| s.accepted && s.step < step) {
        let title = STEPS.iter().find(|d| d.step == s.step).map_or("", |d| d.title.as_str());
        user.push_str(&format!("\n\n--- DECIDED IN STEP {}: {title} ---\n{}", s.step, s.content));
    }
    user.push_str(&format!(
        "\n\n=== NOW DO STEP {step}: {} ===\nGoal: {}\nYour task: {}",
        def.title, def.goal, def.task
    ));
    if !notes.trim().is_empty() {
        user.push_str(&format!("\n\nThe founder's own input for this step (it wins over your guesses):\n{notes}"));
    }
    Ok((system, user))
}

// ─── Asking the AI ───

/// The database is only locked before and after the call, so the app stays usable while it waits.
pub fn run_framework(db: &Mutex<Connection>, node_id: &str, framework: &str) -> Result<Evaluation, String> {
    let name =
        &FRAMEWORKS.iter().find(|f| f.id == framework).ok_or_else(|| format!("Unknown framework: {framework}"))?.name;
    let system = format!(
        "You are a strategy analyst helping a founder decide whether a niche suits them. Run a {name} analysis. {HONESTY}\n\
Return ONLY valid JSON in this shape. \"summary\" is 2-3 plain sentences with the conclusion.\n{}",
        shape(framework)
    );
    let (user, born) = {
        let conn = db.lock().unwrap();
        (niche_context(&conn, node_id)?, db::get_node(&conn, node_id)?.created_at)
    };
    let reply = service::chat(&system, &user, true)?;
    let data = service::parse_json(&reply.text)?;
    let conn = db.lock().unwrap();
    db::still_there(&conn, node_id, born)?;
    save_result(&conn, node_id, framework, &data, &reply.model)
        .map_err(|e| format!("The AI's {name} answer could not be used: {e}. Try again."))
}

pub fn save_founder(conn: &Connection, profile: &Value) -> Result<(), String> {
    conn.execute(
        "INSERT INTO founder_profile (id, data) VALUES (1, ?1) ON CONFLICT(id) DO UPDATE SET data = excluded.data",
        [profile.to_string()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Returns a draft without saving it, so it can never overwrite text the founder wrote. Comes with the
/// `created_at` of the niche it was written for.
pub fn draft_step(db: &Mutex<Connection>, node_id: &str, step: i64, notes: &str) -> Result<(String, i64), String> {
    let ((system, user), born) = {
        let conn = db.lock().unwrap();
        (step_prompt(&conn, node_id, step, notes)?, db::get_node(&conn, node_id)?.created_at)
    };
    Ok((service::chat(&system, &user, false)?.text, born))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn setup() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        db::init_tables(&conn).unwrap();
        crate::seed::seed_database(&conn).unwrap();
        conn
    }

    #[test]
    fn catalogues_are_complete() {
        assert_eq!(FRAMEWORKS.iter().map(|f| f.weight).sum::<f64>() + STEPS_WEIGHT, 100.0);
        assert_eq!(STEPS.len() as i64, STEP_COUNT);
        assert!(STEPS.iter().enumerate().all(|(i, s)| s.step == i as i64 + 1));
        assert!(FRAMEWORKS.iter().all(|f| !shape(&f.id).is_empty()));
    }

    #[test]
    fn scores_point_the_right_way() {
        let forces = |n: f64| json!({"forces": [{"score": n}, {"score": n}]});
        assert_eq!(score("porters-5", &forces(1.0)).unwrap(), 100.0);
        assert_eq!(score("porters-5", &forces(10.0)).unwrap(), 0.0);

        let barriers = |n: f64| score("barriers", &json!({"barriers": [{"score": n}]})).unwrap();
        assert_eq!(barriers(3.0), 100.0);
        assert!(barriers(1.0) < barriers(3.0) && barriers(9.0) < barriers(1.0));

        let som = |n: f64| score("tam-sam-som", &json!({"tam": 1e10, "sam": 1e9, "som": n})).unwrap();
        assert_eq!((som(1e4), som(1e7), som(0.0)), (0.0, 100.0, 0.0));

        let vrio = |v, r, i, o| {
            score("vrio", &json!({"resources": [{"valuable": v, "rare": r, "inimitable": i, "organized": o}]})).unwrap()
        };
        assert_eq!(vrio(true, true, true, true), 100.0);
        assert_eq!(vrio(false, true, true, true), 10.0);

        assert_eq!(score("jtbd", &json!({"jobs": [{"importance": 10, "satisfaction": 1}]})).unwrap(), 100.0);
        assert_eq!(score("blue-ocean", &json!({"factors": [{"industry": 5, "you": 5}]})).unwrap(), 0.0);
        assert_eq!(score("bcg", &json!({"marketGrowthPct": 40, "relativeShare": 0})).unwrap(), 70.0);
        assert_eq!(score("lean-canvas", &json!({"problem": "x", "solution": " "})).unwrap(), 11.0);
        let swot =
            json!({"strengths": [{"impact": 6}], "weaknesses": [{"impact": 2}], "opportunities": [], "threats": []});
        assert_eq!(score("swot", &swot).unwrap(), 75.0);
    }

    #[test]
    fn unusable_ai_answers_are_rejected() {
        assert!(score("porters-5", &json!({"forces": []})).is_err());
        assert!(score("porters-5", &json!({"forces": [{"score": "high"}]})).is_err());
        assert!(score("tam-sam-som", &json!({"tam": 1, "sam": 2, "som": 3})).is_err());
        assert!(
            score("swot", &json!({"strengths": [], "weaknesses": [], "opportunities": [], "threats": []})).is_err()
        );
        assert!(score("nope", &json!({})).is_err());
        // These have fields the user can change, which needs them to be what they should be.
        assert!(score("vrio", &json!({"resources": ["Experience"]})).is_err());
        assert!(score("vrio", &json!({"resources": [{"valuable": "yes"}]})).is_err());
        assert!(score("lean-canvas", &json!(["Falls"])).is_err());
        assert!(score("lean-canvas", &json!({"problem": ["Falls", "Fear"]})).is_err());
    }

    #[test]
    fn fit_score_averages_what_is_done() {
        let conn = setup();
        assert_eq!(evaluation(&conn, "health").unwrap().fit_score, None);
        let bcg = json!({"marketGrowthPct": 20, "relativeShare": 0});
        assert_eq!(save_result(&conn, "health", "bcg", &bcg, "m").unwrap().fit_score, Some(70.0));

        write_step(&conn, "health", 1, "", "done", true).unwrap();
        assert_eq!(evaluation(&conn, "health").unwrap().fit_score, Some(70.0)); // unfinished plan: no effect
        for s in 2..=24 {
            write_step(&conn, "health", s, "", "done", true).unwrap();
        }
        let e = evaluation(&conn, "health").unwrap();
        assert_eq!(e.fit_score, Some(90.0)); // (5*70 + 10*100) / 15
        assert_eq!(db::get_node(&conn, "health").unwrap().fit_score, e.fit_score);

        // Running again replaces, never duplicates.
        assert_eq!(save_result(&conn, "health", "bcg", &bcg, "m").unwrap().results.len(), 1);
    }

    #[test]
    fn context_chain_uses_only_accepted_earlier_steps() {
        let conn = setup();
        write_step(&conn, "health", 1, "", "ACCEPTED-ONE", true).unwrap();
        write_step(&conn, "health", 2, "", "DRAFT-TWO", false).unwrap();
        write_step(&conn, "health", 5, "", "LATER-FIVE", true).unwrap();
        let (_, user) = step_prompt(&conn, "health", 3, "my own note").unwrap();
        assert!(user.contains("ACCEPTED-ONE") && user.contains("my own note"));
        assert!(!user.contains("DRAFT-TWO") && !user.contains("LATER-FIVE"));
        assert!(step_prompt(&conn, "health", 25, "").is_err());
        assert!(write_step(&conn, "health", 0, "", "", false).is_err());
    }

    #[test]
    fn empty_step_cannot_be_accepted() {
        let conn = setup();
        write_step(&conn, "health", 1, "notes", "  ", true).unwrap();
        assert_eq!(evaluation(&conn, "health").unwrap().accepted_steps, 0);
    }
}
