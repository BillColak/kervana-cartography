use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SubNicheSuggestion {
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub pain_points: Vec<String>,
    #[serde(default)]
    pub audiences: Vec<String>,
    #[serde(default)]
    pub competition_level: String,
    #[serde(default)]
    pub keywords: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PainPointResult {
    pub frustration: String,
    #[serde(default)]
    pub user_quote: String,
    #[serde(default)]
    pub why_solutions_fail: String,
    pub severity: f64,
}

/// The four factors are 0-1, `final_score` is 0-100.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ValidationResult {
    pub market_depth: f64,
    pub competition_intensity: f64,
    pub pain_severity: f64,
    pub monetization_potential: f64,
    pub final_score: f64,
    #[serde(default)]
    pub summary: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ResearchJob {
    pub id: String,
    pub node_id: String,
    pub job_type: String,
    pub status: String,
    pub result_json: Option<String>,
    pub error_message: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExpandNodeResponse {
    pub suggestions: Vec<SubNicheSuggestion>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PainPointsResponse {
    pub pain_points: Vec<PainPointResult>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ValidateResponse {
    pub validation: ValidationResult,
}
