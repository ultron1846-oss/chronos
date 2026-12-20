//! Fable 5.2max integration for Chronos
//! Provides Fable-as-model reasoning capabilities

use chronos_core::{CoreError, ExprId, ReasoningContext, FableReasoningEngine, FableReasoningResult, ParsedChronosCommand};
use std::sync::Arc;
use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum FableError {
    #[error("API request failed: {0}")]
    ApiError(String),
    #[error("Invalid response: {0}")]
    InvalidResponse(String),
    #[error("Serialization error: {0}")]
    SerializationError(String),
    #[error("Network error: {0}")]
    NetworkError(String),
    #[error("Configuration error: {0}")]
    ConfigError(String),
}

/// Reasoning effort levels matching Fable 5.2max
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffort {
    Low,
    Medium,
    High,
    Max,
}

impl ReasoningEffort {
    /// Get approximate token budget for this effort level
    pub fn token_budget(&self) -> u32 {
        match self {
            ReasoningEffort::Low => 100,
            ReasoningEffort::Medium => 1000,
            ReasoningEffort::High => 5000,
            ReasoningEffort::Max => 20000,
        }
    }

    /// Get as string for API
    pub fn as_str(&self) -> &'static str {
        match self {
            ReasoningEffort::Low => "low",
            ReasoningEffort::Medium => "medium",
            ReasoningEffort::High => "high",
            ReasoningEffort::Max => "max",
        }
    }
}

/// Fable API client configuration
#[derive(Debug, Clone)]
pub struct FableConfig {
    pub api_key: String,
    pub model: String,
    pub base_url: String,
    pub reasoning_effort: ReasoningEffort,
    pub max_tokens: u32,
    pub temperature: f32,
    pub timeout_secs: u64,
}

impl Default for FableConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            model: "fable-5.2max".to_string(),
            base_url: "https://api.anthropic.com/v1".to_string(),
            reasoning_effort: ReasoningEffort::Max,
            max_tokens: 8192,
            temperature: 0.1,
            timeout_secs: 60,
        }
    }
}

/// Fable API request/response structures
#[derive(Debug, Serialize)]
struct FableRequest {
    model: String,
    messages: Vec<FableMessage>,
    max_tokens: u32,
    temperature: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_effort: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct FableMessage {
    role: String,
    content: String,
}

#[derive(Debug, Deserialize)]
struct FableResponse {
    content: Vec<FableContent>,
    #[allow(dead_code)]
    usage: Option<FableUsage>,
}

#[derive(Debug, Deserialize)]
struct FableContent {
    #[serde(rename = "type")]
    content_type: String,
    text: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FableUsage {
    #[allow(dead_code)]
    input_tokens: u32,
    #[allow(dead_code)]
    output_tokens: u32,
}

/// Fable HTTP client
#[cfg(feature = "fable")]
pub struct FableClient {
    client: reqwest::Client,
    config: FableConfig,
}

#[cfg(feature = "fable")]
impl FableClient {
    /// Create a new Fable client
    pub fn new(config: FableConfig) -> Result<Self, FableError> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(config.timeout_secs))
            .build()
            .map_err(|e| FableError::NetworkError(e.to_string()))?;

        Ok(Self { client, config })
    }

    /// Send a request to Fable API
    pub async fn send(&self, messages: Vec<FableMessage>) -> Result<String, FableError> {
        let request = FableRequest {
            model: self.config.model.clone(),
            messages,
            max_tokens: self.config.max_tokens,
            temperature: self.config.temperature,
            reasoning_effort: Some(self.config.reasoning_effort.as_str().to_string()),
        };

        let response = self.client
            .post(&format!("{}/messages", self.config.base_url))
            .header("x-api-key", &self.config.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json")
            .json(&request)
            .send()
            .await
            .map_err(|e| FableError::NetworkError(e.to_string()))?;

        let status = response.status();
        if !status.is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return Err(FableError::ApiError(format!("HTTP {}: {}", status, error_text)));
        }

        let fable_response: FableResponse = response
            .json()
            .await
            .map_err(|e| FableError::SerializationError(e.to_string()))?;

        let text = fable_response.content
            .iter()
            .filter_map(|c| c.text.as_ref())
            .collect::<Vec<_>>()
            .join("");

        Ok(text)
    }
}

/// Stub client for when fable feature is not enabled
#[cfg(not(feature = "fable"))]
pub struct FableClient;

#[cfg(not(feature = "fable"))]
impl FableClient {
    pub fn new(_config: FableConfig) -> Result<Self, FableError> {
        Err(FableError::ConfigError("fable feature not enabled".to_string()))
    }

    pub async fn send(&self, _messages: Vec<FableMessage>) -> Result<String, FableError> {
        Err(FableError::ConfigError("fable feature not enabled".to_string()))
    }
}

/// Main Fable neural engine for Chronos integration
pub struct FableNeuralEngine {
    client: Arc<FableClient>,
    config: FableConfig,
    system_prompts: HashMap<String, String>,
}

impl FableNeuralEngine {
    /// Create a new Fable neural engine
    pub fn new(config: FableConfig) -> Result<Self, FableError> {
        let client = Arc::new(FableClient::new(config.clone())?);

        let mut system_prompts = HashMap::new();
        system_prompts.insert("tactic".to_string(), Self::tactic_system_prompt());
        system_prompts.insert("premise".to_string(), Self::premise_system_prompt());
        system_prompts.insert("search".to_string(), Self::search_system_prompt());
        system_prompts.insert("translate".to_string(), Self::translate_system_prompt());

        Ok(Self {
            client,
            config,
            system_prompts,
        })
    }

    /// Create with default config (requires FABLE_API_KEY env var)
    pub fn from_env() -> Result<Self, FableError> {
        let api_key = std::env::var("FABLE_API_KEY")
            .map_err(|_| FableError::ConfigError("FABLE_API_KEY not set".to_string()))?;

        let config = FableConfig {
            api_key,
            ..Default::default()
        };

        Self::new(config)
    }

    /// System prompt for tactic prediction
    fn tactic_system_prompt() -> String {
        r#"You are an expert mathematician using the Chronos proof assistant.
Your task is to predict the next tactic(s) to apply to prove a goal.

Available tactics:
- rw <lemma> : Rewrite using equality
- simp [lemmas] : Simplify using lemmas
- linarith : Linear arithmetic
- ring : Ring normalization
- field : Field normalization
- norm_num : Numerical normalization
- induction <var> : Induction on variable
- cases <expr> : Case analysis
- apply <lemma> : Apply a lemma
- intro : Introduce hypotheses
- split : Split conjunction/disjunction
- constructor : Constructor for inductive types
- tauto : Tautology solver
- nlinarith : Non-linear arithmetic
- omega : Presburger arithmetic

Output as JSON array of objects with:
- "tactic": string
- "args": array of strings (Chronos expressions)
- "confidence": number (0-1)
- "justification": string"#.to_string()
    }

    fn premise_system_prompt() -> String {
        r#"You are an expert mathematician selecting relevant premises for a proof.
Given a goal and a list of candidate premises, select the k most relevant ones.

Consider:
- Symbol overlap with goal
- Structural similarity
- Logical relevance
- Proof strategy fit

Output as JSON array of indices (0-based) of selected premises."#.to_string()
    }

    fn search_system_prompt() -> String {
        r#"You are guiding a proof search in the Chronos theorem prover.
Given a goal and search state, provide the next search action.

Output as JSON object with:
- "action": "expand" | "backtrack" | "apply" | "lemma"
- "tactic": string (if action is "apply")
- "args": array of strings
- "reasoning": string explaining your choice
- "confidence": number (0-1)"#.to_string()
    }

    fn translate_system_prompt() -> String {
        r#"You translate natural language math queries into Chronos commands.

Chronos command formats:
- differentiate <expr> wrt <var>
- integrate <expr> <var> [from <lower> to <upper>]
- simplify <expr>
- solve <equation> for <var>
- prove <statement>
- series <expr> at <var>=<center> order <n>
- limit <expr> as <var>-><point>
- groebner <equations> variables <vars>

Output as JSON:
{
  "command": "chronos command string",
  "confidence": number,
  "explanation": "string"
}"#.to_string()
    }

    /// Build messages for tactic prediction
    fn build_tactic_messages(&self, goal: ExprId, context: &ReasoningContext, budget: u32) -> Vec<FableMessage> {
        let goal_str = format!("Goal: {}", goal.0); // Would use pretty printer in real impl
        let context_str = format!("Context: {} steps, {} hypotheses, budget: {}",
            context.step_count(), context.hypotheses.len(), budget);

        vec![
            FableMessage {
                role: "system".to_string(),
                content: self.system_prompts.get("tactic").cloned().unwrap_or_default(),
            },
            FableMessage {
                role: "user".to_string(),
                content: format!("{}\n{}\n\nPredict next tactic(s).", goal_str, context_str),
            },
        ]
    }

    /// Predict tactics using Fable
    pub async fn predict_tactic_fable(
        &self,
        goal: ExprId,
        context: &ReasoningContext,
        budget: u32,
    ) -> Result<Vec<FableReasoningResult>, FableError> {
        let messages = self.build_tactic_messages(goal, context, budget);
        let response = self.client.send(messages).await?;

        // Parse JSON response
        let predictions: Vec<serde_json::Value> = serde_json::from_str(&response)
            .map_err(|e| FableError::SerializationError(e.to_string()))?;

        let results = predictions.into_iter()
            .filter_map(|v| {
                let tactic = v.get("tactic")?.as_str()?;
                let args = v.get("args")?.as_array()?
                    .iter()
                    .filter_map(|a| a.as_str().map(|s| s.to_string()))
                    .collect();
                let confidence = v.get("confidence")?.as_f64?() as f32;
                let justification = v.get("justification")?.as_str()?.to_string();

                Some(FableReasoningResult {
                    tactic: tactic.to_string(),
                    args,
                    confidence,
                    justification,
                    remaining_budget: Some(budget.saturating_sub(1)),
                })
            })
            .collect();

        Ok(results)
    }

    /// Select premises using Fable
    pub async fn select_premises_fable(
        &self,
        goal: ExprId,
        candidates: &[ExprId],
        k: usize,
        _context: &ReasoningContext,
    ) -> Result<Vec<ExprId>, FableError> {
        let messages = vec![
            FableMessage {
                role: "system".to_string(),
                content: self.system_prompts.get("premise").cloned().unwrap_or_default(),
            },
            FableMessage {
                role: "user".to_string(),
                content: format!(
                    "Goal: {}\nCandidates: {:?}\nSelect top {} premises.",
                    goal.0, candidates, k
                ),
            },
        ];

        let response = self.client.send(messages).await?;
        let indices: Vec<usize> = serde_json::from_str(&response)
            .map_err(|e| FableError::SerializationError(e.to_string()))?;

        let selected = indices.into_iter()
            .filter(|&i| i < candidates.len())
            .map(|i| candidates[i])
            .collect();

        Ok(selected)
    }

    /// Guided search using Fable
    pub async fn guided_search_fable(
        &self,
        goal: ExprId,
        max_depth: usize,
        budget: u32,
        context: &ReasoningContext,
    ) -> Result<Vec<String>, FableError> {
        let messages = vec![
            FableMessage {
                role: "system".to_string(),
                content: self.system_prompts.get("search").cloned().unwrap_or_default(),
            },
            FableMessage {
                role: "user".to_string(),
                content: format!(
                    "Goal: {}\nDepth: {}\nBudget: {}\nContext: {} steps",
                    goal.0, max_depth, budget, context.step_count()
                ),
            },
        ];

        let response = self.client.send(messages).await?;
        let action: serde_json::Value = serde_json::from_str(&response)
            .map_err(|e| FableError::SerializationError(e.to_string()))?;

        // Extract tactic from action
        let tactic = action.get("tactic")
            .and_then(|t| t.as_str())
            .unwrap_or("simplify");

        Ok(vec![tactic.to_string()])
    }

    /// Translate natural language to Chronos command using Fable
    pub async fn translate_natural_language_fable(
        &self,
        text: &str,
        _context: &ReasoningContext,
    ) -> Result<ParsedChronosCommand, FableError> {
        let messages = vec![
            FableMessage {
                role: "system".to_string(),
                content: self.system_prompts.get("translate").cloned().unwrap_or_default(),
            },
            FableMessage {
                role: "user".to_string(),
                content: text.to_string(),
            },
        ];

        let response = self.client.send(messages).await?;
        let parsed: serde_json::Value = serde_json::from_str(&response)
            .map_err(|e| FableError::SerializationError(e.to_string()))?;

        let command = parsed.get("command")
            .and_then(|c| c.as_str())
            .ok_or_else(|| FableError::InvalidResponse("No command in response".to_string()))?;

        let confidence = parsed.get("confidence")
            .and_then(|c| c.as_f64())
            .unwrap_or(0.5) as f32;

        let explanation = parsed.get("explanation")
            .and_then(|e| e.as_str())
            .unwrap_or("Fable translation")
            .to_string();

        Ok(ParsedChronosCommand {
            intent: "fable_translate".to_string(),
            command: command.to_string(),
            confidence,
            entities: vec![],
        })
    }
}

// Stub implementation when fable feature is disabled
#[cfg(not(feature = "fable"))]
impl FableNeuralEngine {
    pub fn new(_config: FableConfig) -> Result<Self, FableError> {
        Err(FableError::ConfigError("fable feature not enabled".to_string()))
    }

    pub fn from_env() -> Result<Self, FableError> {
        Err(FableError::ConfigError("fable feature not enabled".to_string()))
    }

    pub async fn predict_tactic_fable(
        &self,
        _goal: ExprId,
        _context: &ReasoningContext,
        _budget: u32,
    ) -> Result<Vec<FableReasoningResult>, FableError> {
        Err(FableError::ConfigError("fable feature not enabled".to_string()))
    }

    pub async fn select_premises_fable(
        &self,
        _goal: ExprId,
        _candidates: &[ExprId],
        _k: usize,
        _context: &ReasoningContext,
    ) -> Result<Vec<ExprId>, FableError> {
        Err(FableError::ConfigError("fable feature not enabled".to_string()))
    }

    pub async fn guided_search_fable(
        &self,
        _goal: ExprId,
        _max_depth: usize,
        _budget: u32,
        _context: &ReasoningContext,
    ) -> Result<Vec<String>, FableError> {
        Err(FableError::ConfigError("fable feature not enabled".to_string()))
    }

    pub async fn translate_natural_language_fable(
        &self,
        _text: &str,
        _context: &ReasoningContext,
    ) -> Result<ParsedChronosCommand, FableError> {
        Err(FableError::ConfigError("fable feature not enabled".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_reasoning_effort_budget() {
        assert_eq!(ReasoningEffort::Low.token_budget(), 100);
        assert_eq!(ReasoningEffort::Medium.token_budget(), 1000);
        assert_eq!(ReasoningEffort::High.token_budget(), 5000);
        assert_eq!(ReasoningEffort::Max.token_budget(), 20000);
    }

    #[test]
    fn test_fable_config_default() {
        let config = FableConfig::default();
        assert_eq!(config.model, "fable-5.2max");
        assert_eq!(config.reasoning_effort, ReasoningEffort::Max);
    }
}