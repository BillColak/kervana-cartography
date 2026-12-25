use serde_json::{json, Value};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

/// Room for a long answer plus the model's own thinking, which counts against the same limit.
const MAX_TOKENS: u32 = 16_000;

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(240))
        .build()
        .expect("HTTP client")
});

/// Providers whose key was refused since the app started; skipped until the next start.
static REFUSED: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

#[derive(Debug, Clone, PartialEq)]
pub struct Provider {
    pub name: &'static str,
    key: String,
    model: String,
}

#[derive(Debug)]
pub struct Reply {
    pub text: String,
    pub model: String,
}

#[derive(Debug)]
enum ChatError {
    BadKey(String),
    Other(String),
}

/// Every provider with a key set, in the order they are tried.
fn configured(env: impl Fn(&str) -> Option<String>) -> Vec<Provider> {
    [
        ("claude", "ANTHROPIC", "claude-sonnet-5-5"),
        ("gemini", "GEMINI", "gemini-flash-latest"),
        ("openai", "OPENAI", "gpt-4o-mini"),
    ]
    .into_iter()
    .filter_map(|(name, prefix, default_model)| {
        Some(Provider {
            name,
            key: env(&format!("{prefix}_API_KEY"))?,
            model: env(&format!("{prefix}_MODEL")).unwrap_or_else(|| default_model.to_string()),
        })
    })
    .collect()
}

pub fn env_var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

/// Providers that have a key which hasn't been refused.
pub fn providers() -> Vec<Provider> {
    let refused = REFUSED.lock().unwrap();
    configured(env_var).into_iter().filter(|p| !refused.contains(&p.name)).collect()
}

impl Provider {
    async fn send(&self, req: reqwest::RequestBuilder) -> Result<Value, ChatError> {
        let response = req
            .send()
            .await
            .map_err(|e| ChatError::Other(format!("Could not reach {}: {}", self.name, e.without_url())))?;
        let status = response.status();
        let body: Value = response.json().await.unwrap_or(Value::Null);
        if status.is_success() {
            return Ok(body);
        }
        let detail = body["error"]["message"].as_str().unwrap_or("no details given");
        let message = format!("{} answered {}: {}", self.name, status, detail);
        // Google reports a wrong key as 400, everyone else as 401 or 403.
        if matches!(status.as_u16(), 401 | 403) || detail.contains("API key not valid") {
            Err(ChatError::BadKey(message))
        } else {
            Err(ChatError::Other(message))
        }
    }

    async fn chat(&self, system: &str, user: &str, json: bool) -> Result<String, ChatError> {
        let (text, stop) = match self.name {
            "claude" => {
                let body = self
                    .send(
                        CLIENT
                            .post("https://api.anthropic.com/v1/messages")
                            .header("x-api-key", &self.key)
                            .header("anthropic-version", "2023-06-01")
                            .json(&json!({
                                "model": self.model,
                                "max_tokens": MAX_TOKENS,
                                "system": system,
                                "messages": [{ "role": "user", "content": user }],
                            })),
                    )
                    .await?;
                (join_text(&body["content"]), body["stop_reason"].clone())
            }
            "gemini" => {
                let mut config = json!({ "maxOutputTokens": MAX_TOKENS });
                if json {
                    config["responseMimeType"] = json!("application/json");
                }
                let url = format!(
                    "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
                    self.model
                );
                let body = self
                    .send(CLIENT.post(url).header("x-goog-api-key", &self.key).json(&json!({
                        "systemInstruction": { "parts": [{ "text": system }] },
                        "contents": [{ "role": "user", "parts": [{ "text": user }] }],
                        "generationConfig": config,
                    })))
                    .await?;
                let candidate = &body["candidates"][0];
                (join_text(&candidate["content"]["parts"]), candidate["finishReason"].clone())
            }
            _ => {
                let base = env_var("OPENAI_API_BASE").unwrap_or_else(|| "https://api.openai.com".into());
                let mut request = json!({
                    "model": self.model,
                    "messages": [
                        { "role": "system", "content": system },
                        { "role": "user", "content": user },
                    ],
                });
                if json {
                    request["response_format"] = json!({ "type": "json_object" });
                }
                let body = self
                    .send(CLIENT.post(format!("{base}/v1/chat/completions")).bearer_auth(&self.key).json(&request))
                    .await?;
                let choice = &body["choices"][0];
                (
                    choice["message"]["content"].as_str().unwrap_or_default().to_string(),
                    choice["finish_reason"].clone(),
                )
            }
        };

        let stop = stop.as_str().unwrap_or_default().to_lowercase();
        if stop == "max_tokens" || stop == "length" {
            return Err(ChatError::Other(format!("{} ran out of room before finishing. Try again.", self.name)));
        }
        if text.trim().is_empty() {
            return Err(ChatError::Other(format!("{} gave no answer (reason: {}).", self.name, stop)));
        }
        Ok(text)
    }
}

/// Join the text parts of an answer, leaving out the model's thinking.
fn join_text(parts: &Value) -> String {
    parts
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["thought"] != json!(true))
        .filter_map(|p| p["text"].as_str())
        .collect()
}

/// Pull the JSON object out of an answer, ignoring code fences or text around it.
pub fn parse_json(text: &str) -> Result<Value, String> {
    let object = text.find('{').zip(text.rfind('}')).filter(|(a, b)| a < b).map(|(a, b)| &text[a..=b]);
    serde_json::from_str(object.unwrap_or(text))
        .map_err(|e| format!("The AI did not return readable data ({e}). Try again."))
}

/// Ask the first provider whose key works.
pub async fn chat(system: &str, user: &str, json: bool) -> Result<Reply, String> {
    let mut last_error =
        "No working AI key. Set ANTHROPIC_API_KEY, GEMINI_API_KEY or OPENAI_API_KEY in the .env file and restart.".to_string();
    for p in providers() {
        match p.chat(system, user, json).await {
            Ok(text) => return Ok(Reply { text, model: p.model }),
            // A dead key shouldn't block the next provider's working one.
            Err(ChatError::BadKey(e)) => {
                REFUSED.lock().unwrap().push(p.name);
                last_error = e;
            }
            Err(ChatError::Other(e)) => return Err(e),
        }
    }
    Err(last_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn providers_follow_the_keys_that_are_set() {
        let with = |set: &'static [(&str, &str)]| {
            configured(move |name| set.iter().find(|(k, _)| *k == name).map(|(_, v)| v.to_string()))
        };
        assert!(with(&[]).is_empty());
        let both = with(&[("OPENAI_API_KEY", "a"), ("ANTHROPIC_API_KEY", "b"), ("OPENAI_MODEL", "custom")]);
        assert_eq!(both.iter().map(|p| p.name).collect::<Vec<_>>(), ["claude", "openai"]);
        assert_eq!(both[1].model, "custom");
    }

    #[test]
    fn json_is_found_inside_an_answer() {
        assert_eq!(parse_json("```json\n{\"a\": 1}\n```").unwrap()["a"], 1);
        assert_eq!(parse_json("Here you go: {\"a\": {\"b\": 2}} hope it helps").unwrap()["a"]["b"], 2);
        assert!(parse_json("sorry").is_err());
        assert!(parse_json("} {").is_err());
    }

    #[test]
    fn thinking_is_left_out() {
        let parts = json!([{ "text": "hmm", "thought": true }, { "type": "thinking", "thinking": "x" }, { "text": "ok" }]);
        assert_eq!(join_text(&parts), "ok");
        assert_eq!(join_text(&Value::Null), "");
    }
}
