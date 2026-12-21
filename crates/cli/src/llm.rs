//! Optional "super brain": a large-language-model fallback.
//!
//! Chronos's built-in engines (symbolic math, word-problem solvers,
//! knowledge base) always answer first. Only when none of them can
//! answer a question — and only if the user has configured an LLM —
//! is the question sent to an OpenAI-compatible chat-completions API.
//!
//! Configuration (environment variables):
//!   * `CHRONOS_LLM_API_KEY`   API key (not needed for local servers
//!                              such as Ollama; see docs/llm-brain.md)
//!   * `CHRONOS_LLM_BASE_URL`  e.g. https://api.openai.com/v1 (default),
//!                              https://openrouter.ai/api/v1, or
//!                              http://localhost:11434/v1 for Ollama
//!   * `CHRONOS_LLM_MODEL`     e.g. gpt-4o-mini (default)
//!
//! The LLM path is behind the `llm` cargo feature (pulls in `ureq`
//! with rustls). Without the feature — or without configuration —
//! [`llm_answer`] always returns `None` and Chronos behaves exactly
//! as before, including the honest "I don't know" fallback.

use std::time::Duration;

/// Runtime configuration for the LLM fallback.
#[derive(Debug, Clone)]
pub struct LlmConfig {
    /// API root, e.g. "https://api.openai.com/v1" (no trailing slash).
    pub base_url: String,
    /// Model name sent in the request body.
    pub model: String,
    /// Bearer token, if the endpoint needs one.
    pub api_key: Option<String>,
}

fn env_nonempty(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string())
}

/// Read the LLM configuration from the environment. Returns `None`
/// when neither an API key nor a base URL is configured — the brain
/// stays asleep and Chronos answers only with its built-in engines.
pub fn config_from_env() -> Option<LlmConfig> {
    let api_key = env_nonempty("CHRONOS_LLM_API_KEY");
    let base = env_nonempty("CHRONOS_LLM_BASE_URL");
    if api_key.is_none() && base.is_none() {
        return None;
    }
    let base_url = base
        .unwrap_or_else(|| "https://api.openai.com/v1".to_string())
        .trim_end_matches('/')
        .to_string();
    let model =
        env_nonempty("CHRONOS_LLM_MODEL").unwrap_or_else(|| "gpt-4o-mini".to_string());
    Some(LlmConfig {
        base_url,
        model,
        api_key,
    })
}

fn debug(msg: &str) {
    if std::env::var_os("CHRONOS_DEBUG").is_some() {
        eprintln!("[llm] {}", msg);
    }
}

/// Build the JSON request body for a chat-completions call.
pub fn build_request_body(model: &str, question: &str) -> String {
    let body = serde_json::json!({
        "model": model,
        "messages": [
            {
                "role": "system",
                "content": "You are Chronos, a helpful assistant. \
Answer the user's question concisely and correctly. Give just the \
answer unless an explanation is asked for."
            },
            {"role": "user", "content": question}
        ],
        "temperature": 0.2
    });
    body.to_string()
}

/// Extract the assistant's reply from a chat-completions JSON body.
pub fn parse_completion(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let content = v["choices"][0]["message"]["content"].as_str()?;
    let content = content.trim();
    if content.is_empty() {
        return None;
    }
    Some(truncate(content))
}

fn truncate(s: &str) -> String {
    const MAX_CHARS: usize = 2000;
    if s.chars().count() <= MAX_CHARS {
        return s.to_string();
    }
    let mut out: String = s.chars().take(MAX_CHARS).collect();
    out.push('\u{2026}');
    out
}

/// Ask the configured LLM `question`. Returns `None` when the LLM is
/// not configured, the feature is disabled, or the request fails —
/// callers then fall through to Chronos's honest fallback.
pub fn llm_answer(question: &str) -> Option<String> {
    let cfg = config_from_env()?;
    llm_answer_with(&cfg, question.trim())
}

#[cfg(feature = "llm")]
pub fn llm_answer_with(cfg: &LlmConfig, question: &str) -> Option<String> {
    if question.is_empty() {
        return None;
    }
    let url = format!("{}/chat/completions", cfg.base_url);
    let body = build_request_body(&cfg.model, question);
    let mut req = ureq::post(&url)
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(30));
    if let Some(key) = &cfg.api_key {
        req = req.set("Authorization", &format!("Bearer {}", key));
    }
    let resp = match req.send_string(&body) {
        Ok(r) => r,
        Err(ureq::Error::Status(code, _)) => {
            debug(&format!("HTTP {} from LLM endpoint", code));
            return None;
        }
        Err(e) => {
            debug(&format!("LLM request failed: {}", e));
            return None;
        }
    };
    match resp.into_string() {
        Ok(text) => parse_completion(&text),
        Err(e) => {
            debug(&format!("LLM response read failed: {}", e));
            None
        }
    }
}

#[cfg(not(feature = "llm"))]
pub fn llm_answer_with(cfg: &LlmConfig, _question: &str) -> Option<String> {
    debug(&format!(
        "LLM configured for {} but built without --features llm; ignoring",
        cfg.base_url
    ));
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_completion() {
        let j = r#"{"choices":[{"message":{"role":"assistant","content":"  The answer is 42. "}}]}"#;
        assert_eq!(parse_completion(j).as_deref(), Some("The answer is 42."));
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_completion("{}").is_none());
        assert!(parse_completion("not json").is_none());
        assert!(
            parse_completion(r#"{"choices":[{"message":{"content":"  "}}]}"#).is_none()
        );
    }

    #[test]
    fn builds_request_body_shape() {
        let body = build_request_body("test-model", "What is 2+2?");
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["model"], "test-model");
        assert_eq!(v["messages"][0]["role"], "system");
        assert_eq!(v["messages"][1]["role"], "user");
        assert_eq!(v["messages"][1]["content"], "What is 2+2?");
    }

    #[test]
    fn disabled_without_env() {
        std::env::remove_var("CHRONOS_LLM_API_KEY");
        std::env::remove_var("CHRONOS_LLM_BASE_URL");
        assert!(config_from_env().is_none());
        assert!(llm_answer("What is the capital of France?").is_none());
    }
}
