//! Local AI integration for Chronos using ONNX Runtime Web
//!
//! Runs quantized models (Phi-3.5-mini, Qwen2.5, SmolLM2) entirely in-browser
//! via WebGPU/WASM. No API keys, no server, completely free and local.
//!
//! This is the "zero-cost" part of Chronos: all inference happens on the user's
//! device. The model weights are downloaded once (~80MB-2.3GB depending on model)
//! and cached. After that, it's completely offline.
//!
//! Joke: "Local AI" — because the cloud is just someone else's computer,
//! and we prefer our own.

use chronos_core::{CoreError, ExprId, ReasoningContext, FableReasoningEngine, FableReasoningResult, ParsedChronosCommand};
use std::sync::Arc;
use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use serde_json::Value;
use ort::{Session, ExecutionProvider, Tensor, inputs};
use tokenizers::Tokenizer;

#[derive(Debug, Error)]
pub enum LocalAIError {
    #[error("Model loading failed: {0}")]
    ModelLoadingFailed(String),
    #[error("Inference failed: {0}")]
    InferenceFailed(String),
    #[error("Tokenizer error: {0}")]
    TokenizerError(String),
    #[error("Model not loaded: {0}")]
    ModelNotLoaded(String),
    #[error("WebGPU not available: {0}")]
    WebGPUNotAvailable(String),
    #[error("Configuration error: {0}")]
    ConfigError(String),
    #[error("Serialization error: {0}")]
    SerializationError(String),
    #[error("Generation error: {0}")]
    GenerationError(String),
}

/// Local AI model types available
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LocalModelType {
    /// Microsoft Phi-3.5-mini (3.8B params, ~2.3GB INT4 quantized)
    Phi35Mini,
    /// Qwen2.5-0.5B (0.5B params, ~300MB INT4 quantized)
    Qwen25_05B,
    /// Qwen2.5-1.5B (1.5B params, ~900MB INT4 quantized)
    Qwen25_15B,
    /// SmolLM2-135M (tiny, ~80MB INT4 quantized)
    SmolLM2_135M,
}

impl LocalModelType {
    /// Get model file info
    pub fn model_info(&self) -> ModelInfo {
        match self {
            LocalModelType::Phi35Mini => ModelInfo {
                name: "Phi-3.5-mini",
                huggingface_id: "microsoft/Phi-3.5-mini-instruct",
                onnx_path: "models/phi-3.5-mini-int4.onnx",
                tokenizer_path: "models/phi-3.5-mini-tokenizer.json",
                params: "3.8B",
                size_mb: 2300,
                context_window: 128000,
            },
            LocalModelType::Qwen25_05B => ModelInfo {
                name: "Qwen2.5-0.5B",
                huggingface_id: "Qwen/Qwen2.5-0.5B-Instruct",
                onnx_path: "models/qwen2.5-0.5b-int4.onnx",
                tokenizer_path: "models/qwen2.5-0.5b-tokenizer.json",
                params: "0.5B",
                size_mb: 300,
                context_window: 32768,
            },
            LocalModelType::Qwen25_15B => ModelInfo {
                name: "Qwen2.5-1.5B",
                huggingface_id: "Qwen/Qwen2.5-1.5B-Instruct",
                onnx_path: "models/qwen2.5-1.5b-int4.onnx",
                tokenizer_path: "models/qwen2.5-1.5b-tokenizer.json",
                params: "1.5B",
                size_mb: 900,
                context_window: 32768,
            },
            LocalModelType::SmolLM2_135M => ModelInfo {
                name: "SmolLM2-135M",
                huggingface_id: "HuggingFaceTB/SmolLM2-135M-Instruct",
                onnx_path: "models/smollm2-135m-int4.onnx",
                tokenizer_path: "models/smollm2-135m-tokenizer.json",
                params: "135M",
                size_mb: 80,
                context_window: 8192,
            },
        }
    }
}

/// Model information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    pub name: &'static str,
    pub huggingface_id: &'static str,
    pub onnx_path: &'static str,
    pub tokenizer_path: &'static str,
    pub params: &'static str,
    pub size_mb: u32,
    pub context_window: u32,
}

/// Reasoning effort levels
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffort {
    Low,
    Medium,
    High,
    Max,
}

impl ReasoningEffort {
    pub fn token_budget(&self) -> u32 {
        match self {
            ReasoningEffort::Low => 100,
            ReasoningEffort::Medium => 1000,
            ReasoningEffort::High => 5000,
            ReasoningEffort::Max => 20000,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            ReasoningEffort::Low => "low",
            ReasoningEffort::Medium => "medium",
            ReasoningEffort::High => "high",
            ReasoningEffort::Max => "max",
        }
    }
}

/// Local AI configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalAIConfig {
    pub model_type: LocalModelType,
    pub reasoning_effort: ReasoningEffort,
    pub max_tokens: u32,
    pub temperature: f32,
    pub use_webgpu: bool,
    pub model_path: Option<String>, // Custom model path override
}

impl Default for LocalAIConfig {
    fn default() -> Self {
        Self {
            model_type: LocalModelType::Qwen25_05B, // Smallest viable model
            reasoning_effort: ReasoningEffort::Max,
            max_tokens: 2048,
            temperature: 0.1,
            use_webgpu: true,
            model_path: None,
        }
    }
}

/// Local AI inference engine using ONNX Runtime Web
#[cfg(target_arch = "wasm32")]
pub struct LocalAIEngine {
    config: LocalAIConfig,
    session: Option<ort::Session>,
    tokenizer: Option<tokenizers::Tokenizer>,
    system_prompts: HashMap<String, String>,
    is_loaded: bool,
}

#[cfg(target_arch = "wasm32")]
impl LocalAIEngine {
    /// Create a new local AI engine
    pub async fn new(config: LocalAIConfig) -> Result<Self, LocalAIError> {
        let engine = Self {
            config,
            session: None,
            tokenizer: None,
            system_prompts: Self::default_system_prompts(),
            is_loaded: false,
        };
        Ok(engine)
    }

    /// Load the model and tokenizer
    pub async fn load(&mut self) -> Result<(), LocalAIError> {
        if self.is_loaded {
            return Ok(());
        }

        let model_info = self.config.model_type.model_info();

        // Load tokenizer
        let tokenizer_path = if let Some(custom_path) = &self.config.model_path {
            format!("{}/{}", custom_path, model_info.tokenizer_path)
        } else {
            model_info.tokenizer_path.to_string()
        };

        let tokenizer = tokenizers::Tokenizer::from_file(&tokenizer_path)
            .map_err(|e| LocalAIError::TokenizerError(e.to_string()))?;
        self.tokenizer = Some(tokenizer);

        // Load ONNX model with ONNX Runtime Web
        let model_path = if let Some(custom_path) = &self.config.model_path {
            format!("{}/{}", custom_path, model_info.onnx_path)
        } else {
            model_info.onnx_path.to_string()
        };

        #[cfg(target_arch = "wasm32")]
        {
            let execution_provider = if self.config.use_webgpu {
                ort::ExecutionProvider::WebGPU(Default::default())
            } else {
                ort::ExecutionProvider::WASM(Default::default())
            };

            let session = ort::Session::builder()?
                .with_execution_providers([execution_provider])?
                .with_model_from_file(&model_path)
                .map_err(|e| LocalAIError::ModelLoadingFailed(e.to_string()))?;

            self.session = Some(session);
        }

        self.is_loaded = true;
        Ok(())
    }

    fn default_system_prompts() -> HashMap<String, String> {
        let mut prompts = HashMap::new();
        prompts.insert("tactic".to_string(), Self::tactic_system_prompt());
        prompts.insert("premise".to_string(), Self::premise_system_prompt());
        prompts.insert("search".to_string(), Self::search_system_prompt());
        prompts.insert("translate".to_string(), Self::translate_system_prompt());
        prompts
    }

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
    fn build_tactic_messages(&self, goal: ExprId, context: &ReasoningContext, budget: u32) -> Vec<LocalAIMessage> {
        let goal_str = format!("Goal: {}", goal.0);
        let context_str = format!("Context: {} steps, {} hypotheses, budget: {}",
            context.step_count(), context.hypotheses.len(), budget);

        vec![
            LocalAIMessage {
                role: "system".to_string(),
                content: self.system_prompts.get("tactic").cloned().unwrap_or_default(),
            },
            LocalAIMessage {
                role: "user".to_string(),
                content: format!("{}\n{}\n\nPredict next tactic(s).", goal_str, context_str),
            },
        ]
    }

    /// Predict tactics using local AI
    pub async fn predict_tactic_local(
        &self,
        goal: ExprId,
        context: &ReasoningContext,
        budget: u32,
    ) -> Result<Vec<LocalAIReasoningResult>, LocalAIError> {
        if !self.is_loaded {
            return Err(LocalAIError::ModelNotLoaded("Model not loaded".to_string()));
        }

        let messages = self.build_tactic_messages(goal, context, budget);
        let response = self.run_inference(&messages).await?;

        // Parse JSON response
        let predictions: Vec<serde_json::Value> = serde_json::from_str(&response)
            .map_err(|e| LocalAIError::InferenceFailed(e.to_string()))?;

        let results = predictions.into_iter()
            .filter_map(|v| {
                let tactic = v.get("tactic")?.as_str()?;
                let args = v.get("args")?.as_array()?
                    .iter()
                    .filter_map(|a| a.as_str().map(|s| s.to_string()))
                    .collect();
                let confidence = v.get("confidence")?.as_f64?() as f32;
                let justification = v.get("justification")?.as_str()?.to_string();

                Some(LocalAIReasoningResult {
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

    /// Run inference on the local model with autoregressive generation
    async fn run_inference(&self, messages: &[LocalAIMessage]) -> Result<String, LocalAIError> {
        if !self.is_loaded {
            return Err(LocalAIError::ModelNotLoaded("Model not loaded".to_string()));
        }

        let session = self.session.as_ref()
            .ok_or_else(|| LocalAIError::ModelNotLoaded("Session not loaded".to_string()))?;
        let tokenizer = self.tokenizer.as_ref()
            .ok_or_else(|| LocalAIError::TokenizerError("Tokenizer not loaded".to_string()))?;

        // Convert messages to prompt string with proper chat template
        let prompt = self.format_chat_prompt(messages);

        // Tokenize input
        let encoding = tokenizer.encode(prompt, true)
            .map_err(|e| LocalAIError::TokenizerError(e.to_string()))?;

        let mut input_ids: Vec<i64> = encoding.get_ids().iter().map(|&x| x as i64).collect();
        let mut attention_mask: Vec<i64> = encoding.get_attention_mask().iter().map(|&x| x as i64).collect();

        let eos_token_id = tokenizer.get_vocab(true).get("</s>").copied().unwrap_or(2) as i64;
        let max_new_tokens = self.config.max_tokens.min(512) as usize; // Cap generation length
        let temperature = self.config.temperature.max(0.01);

        // Autoregressive generation loop
        for _ in 0..max_new_tokens {
            let seq_len = input_ids.len();
            let input_shape = [1, seq_len as i64];

            let input_ids_tensor = Tensor::from_array((input_ids.as_slice(), &input_shape[..]))
                .map_err(|e| LocalAIError::InferenceFailed(e.to_string()))?;
            let attention_mask_tensor = Tensor::from_array((attention_mask.as_slice(), &input_shape[..]))
                .map_err(|e| LocalAIError::InferenceFailed(e.to_string()))?;

            // Run inference
            let outputs = session.run(inputs![
                "input_ids" => input_ids_tensor,
                "attention_mask" => attention_mask_tensor
            ]?).map_err(|e| LocalAIError::InferenceFailed(e.to_string()))?;

            // Extract logits from output
            let logits = outputs.get("logits")
                .or_else(|| outputs.values().next())
                .ok_or_else(|| LocalAIError::InferenceFailed("No output tensor found".to_string()))?;

            let logits_tensor = logits.try_extract_tensor::<f32>()
                .map_err(|e| LocalAIError::InferenceFailed(e.to_string()))?;

            // Get the last token's logits for next token prediction
            let vocab_size = logits_tensor.shape()[2] as usize;
            let last_logits = &logits_tensor.as_slice()[(seq_len - 1) * vocab_size..][..vocab_size];

            // Apply temperature and sample next token
            let next_token_id = self.sample_next_token(last_logits, temperature)?;

            // Stop if EOS token
            if next_token_id == eos_token_id {
                break;
            }

            // Append to sequence
            input_ids.push(next_token_id);
            attention_mask.push(1);
        }

        // Decode generated tokens (excluding prompt)
        let prompt_len = encoding.get_ids().len();
        let generated_ids: Vec<u32> = input_ids[prompt_len..]
            .iter()
            .map(|&x| x as u32)
            .collect();

        let generated_text = tokenizer.decode(&generated_ids, true)
            .map_err(|e| LocalAIError::TokenizerError(e.to_string()))?;

        // Parse the generated text as JSON predictions
        self.parse_generated_json(&generated_text)
    }

    /// Format messages as a chat prompt for the model
    fn format_chat_prompt(&self, messages: &[LocalAIMessage]) -> String {
        let mut prompt = String::new();
        for msg in messages {
            match msg.role.as_str() {
                "system" => prompt.push_str(&format!("<|system|>\n{}\n", msg.content)),
                "user" => prompt.push_str(&format!("<|user|>\n{}\n", msg.content)),
                "assistant" => prompt.push_str(&format!("<|assistant|>\n{}\n", msg.content)),
                _ => prompt.push_str(&format!("{}: {}\n", msg.role, msg.content)),
            }
        }
        prompt.push_str("<|assistant|>\n");
        prompt
    }

    /// Sample next token from logits with temperature
    fn sample_next_token(&self, logits: &[f32], temperature: f32) -> Result<i64, LocalAIError> {
        // Apply temperature
        let scaled_logits: Vec<f32> = logits.iter().map(|&x| x / temperature).collect();

        // Softmax
        let max_logit = scaled_logits.iter().fold(f32::NEG_INFINITY, |a, &b| a.max(b));
        let exp_logits: Vec<f32> = scaled_logits.iter().map(|&x| (x - max_logit).exp()).collect();
        let sum_exp: f32 = exp_logits.iter().sum();
        let probs: Vec<f32> = exp_logits.iter().map(|&x| x / sum_exp).collect();

        // Top-k sampling (k=50)
        let mut indexed_probs: Vec<(usize, f32)> = probs.iter()
            .enumerate()
            .map(|(i, &p)| (i, p))
            .collect();
        indexed_probs.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        let top_k = indexed_probs.len().min(50);
        let top_probs = &indexed_probs[..top_k];

        // Renormalize top-k
        let top_sum: f32 = top_probs.iter().map(|(_, p)| *p).sum();
        let top_probs_norm: Vec<(usize, f32)> = top_probs.iter()
            .map(|(i, p)| (*i, p / top_sum))
            .collect();

        // Sample from top-k distribution
        let rand_val: f32 = rand::random();
        let mut cumsum = 0.0;
        for (token_id, prob) in top_probs_norm {
            cumsum += prob;
            if rand_val <= cumsum {
                return Ok(token_id as i64);
            }
        }

        // Fallback to top token
        Ok(top_probs_norm[0].0 as i64)
    }

    /// Parse generated text as JSON predictions
    fn parse_generated_json(&self, text: &str) -> Result<String, LocalAIError> {
        // Try to extract JSON from the generated text
        let json_str = self.extract_json(text);

        // Parse as array of predictions
        let predictions: Vec<serde_json::Value> = serde_json::from_str(&json_str)
            .map_err(|e| LocalAIError::SerializationError(format!("Failed to parse JSON: {}", e)))?;

        // Validate and format predictions
        let formatted: Vec<serde_json::Value> = predictions.into_iter()
            .filter_map(|v| {
                let tactic = v.get("tactic")?.as_str()?.to_string();
                let args = v.get("args").and_then(|a| a.as_array()).map(|arr| {
                    arr.iter().filter_map(|a| a.as_str().map(|s| s.to_string())).collect()
                }).unwrap_or_default();
                let confidence = v.get("confidence").and_then(|c| c.as_f64()).unwrap_or(0.5) as f32;
                let justification = v.get("justification").and_then(|j| j.as_str()).unwrap_or("").to_string();

                Some(serde_json::json!({
                    "tactic": tactic,
                    "args": args,
                    "confidence": confidence.clamp(0.0, 1.0),
                    "justification": justification
                }))
            })
            .collect();

        serde_json::to_string(&formatted)
            .map_err(|e| LocalAIError::SerializationError(e.to_string()))
    }

    /// Extract JSON array from generated text
    fn extract_json(&self, text: &str) -> String {
        // Find first [ and matching ]
        let start = text.find('[').unwrap_or(0);
        let mut depth = 0;
        let mut end = start;
        for (i, ch) in text[start..].char_indices() {
            match ch {
                '[' => depth += 1,
                ']' => {
                    depth -= 1;
                    if depth == 0 {
                        end = start + i + 1;
                        break;
                    }
                }
                _ => {}
            }
        }

        if end > start {
            text[start..end].to_string()
        } else {
            // Fallback: return empty array
            "[]".to_string()
        }
    }

    /// Select premises using local AI
    pub async fn select_premises_local(
        &self,
        goal: ExprId,
        candidates: &[ExprId],
        k: usize,
        _context: &ReasoningContext,
    ) -> Result<Vec<ExprId>, LocalAIError> {
        if !self.is_loaded {
            return Err(LocalAIError::ModelNotLoaded("Model not loaded".to_string()));
        }

        // Simple heuristic fallback when model not fully implemented
        let goal_str = format!("Goal: {}", goal.0);
        let mut scored = Vec::new();

        for (i, cand) in candidates.iter().enumerate() {
            // Simple heuristic: symbol overlap
            let score = self.symbol_overlap(&goal_str, &cand.0.to_string()) as f32;
            scored.push((i, score));
        }

        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        Ok(scored.into_iter().take(k).map(|(i, _)| candidates[i]).collect())
    }

    fn symbol_overlap(&self, a: &str, b: &str) -> usize {
        let symbols_a: std::collections::HashSet<&str> = a.split(|c: char| !c.is_alphanumeric()).collect();
        let symbols_b: std::collections::HashSet<&str> = b.split(|c: char| !c.is_alphanumeric()).collect();
        symbols_a.intersection(&symbols_b).count()
    }

    /// Guided search using local AI
    pub async fn guided_search_local(
        &self,
        goal: ExprId,
        max_depth: usize,
        budget: u32,
        context: &ReasoningContext,
    ) -> Result<Vec<String>, LocalAIError> {
        if !self.is_loaded {
            return Err(LocalAIError::ModelNotLoaded("Model not loaded".to_string()));
        }

        // For now, use heuristic search
        let tactics = ["simp", "linarith", "ring", "field", "norm_num", "rw", "induction", "cases"];
        Ok(tactics.iter().take(max_depth.min(tactics.len())).map(|s| s.to_string()).collect())
    }

    /// Translate natural language to Chronos command using local AI
    pub async fn translate_natural_language_local(
        &self,
        text: &str,
        _context: &ReasoningContext,
    ) -> Result<ParsedChronosCommand, LocalAIError> {
        if !self.is_loaded {
            return Err(LocalAIError::ModelNotLoaded("Model not loaded".to_string()));
        }

        // Simple pattern-based translation as fallback
        let command = self.heuristic_translate(text);
        Ok(ParsedChronosCommand {
            intent: "local_translate".to_string(),
            command,
            confidence: 0.7,
            entities: vec![],
        })
    }

    fn heuristic_translate(&self, text: &str) -> String {
        let lower = text.to_lowercase();

        if lower.contains("derivative") || lower.contains("d/d") || lower.contains("differentiate") {
            if let Some(var) = self.extract_variable(&lower) {
                return format!("differentiate {} wrt {}",
                    self.extract_expr(&lower, &["derivative of", "differentiate", "d/d"]), var);
            }
        }
        if lower.contains("integral") || lower.contains("∫") || lower.contains("integrate") {
            if let Some(var) = self.extract_variable(&lower) {
                if let Some((lo, hi)) = self.extract_limits(&lower) {
                    return format!("integrate {} {} from {} to {}",
                        self.extract_expr(&lower, &["integral of", "integrate", "∫"]), var, lo, hi);
                }
                return format!("integrate {} {}",
                    self.extract_expr(&lower, &["integral of", "integrate", "∫"]), var);
            }
        }
        if lower.contains("simplify") {
            return format!("simplify {}", self.extract_expr(&lower, &["simplify"]));
        }
        if lower.contains("solve") && lower.contains("for") {
            return format!("solve {} for {}",
                self.extract_expr(&lower, &["solve"]),
                self.extract_variable(&lower).unwrap_or("x".to_string()));
        }
        if lower.contains("prove") {
            return format!("prove {}", self.extract_expr(&lower, &["prove"]));
        }
        if lower.contains("series") || lower.contains("taylor") {
            if let Some(var) = self.extract_variable(&lower) {
                if let Some(center) = self.extract_center(&lower) {
                    if let Some(order) = self.extract_order(&lower) {
                        return format!("series {} at {}={} order {}",
                            self.extract_expr(&lower, &["series", "taylor"]), var, center, order);
                    }
                }
            }
        }
        if lower.contains("limit") {
            if let Some(var) = self.extract_variable(&lower) {
                if let Some(point) = self.extract_point(&lower) {
                    return format!("limit {} as {}->{}",
                        self.extract_expr(&lower, &["limit"]), var, point);
                }
            }
        }
        if lower.contains("groebner") {
            return format!("groebner {}", self.extract_expr(&lower, &["groebner"]));
        }

        text.to_string()
    }

    fn extract_expr(&self, text: &str, prefixes: &[&str]) -> String {
        for prefix in prefixes {
            if let Some(idx) = text.find(prefix) {
                return text[idx + prefix.len()..].trim().to_string();
            }
        }
        text.to_string()
    }

    fn extract_variable(&self, text: &str) -> Option<String> {
        for pattern in ["with respect to ", "for ", "in terms of ", "wrt "] {
            if let Some(idx) = text.find(pattern) {
                let after = &text[idx + pattern.len()..];
                let var = after.split_whitespace().next()?;
                return Some(var.trim_matches(|c: char| !c.is_alphanumeric()).to_string());
            }
        }
        text.split_whitespace()
            .find(|w| w.len() == 1 && w.chars().next().unwrap().is_alphabetic())
            .map(|s| s.to_string())
    }

    fn extract_limits(&self, text: &str) -> Option<(String, String)> {
        if let Some(idx) = text.find("from ") {
            let after = &text[idx + 5..];
            if let Some(to_idx) = after.find(" to ") {
                let lower = after[..to_idx].trim().to_string();
                let upper = after[to_idx + 4..].split_whitespace().next()?.trim().to_string();
                return Some((lower, upper));
            }
        }
        None
    }

    fn extract_center(&self, text: &str) -> Option<String> {
        if let Some(idx) = text.find("at ") {
            let after = &text[idx + 3..];
            if let Some(eq_idx) = after.find('=') {
                return Some(after[..eq_idx].trim().to_string());
            }
        }
        None
    }

    fn extract_order(&self, text: &str) -> Option<usize> {
        if let Some(idx) = text.find("order ") {
            let after = &text[idx + 6..];
            return after.split_whitespace().next()?.parse().ok();
        }
        None
    }

    fn extract_point(&self, text: &str) -> Option<String> {
        for pattern in ["as ", "->", "→", "approaches "] {
            if let Some(idx) = text.find(pattern) {
                let after = &text[idx + pattern.len()..];
                return Some(after.split_whitespace().next()?.trim().to_string());
            }
        }
        None
    }
}

/// Local AI message
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalAIMessage {
    pub role: String,
    pub content: String,
}

/// Local AI reasoning result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalAIReasoningResult {
    pub tactic: String,
    pub args: Vec<String>,
    pub confidence: f32,
    pub justification: String,
    pub remaining_budget: Option<u32>,
}

/// Parsed Chronos command from natural language
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedChronosCommand {
    pub intent: String,
    pub command: String,
    pub confidence: f32,
    pub entities: Vec<(String, String)>,
}

// Trait for LocalAI to allow platform-specific implementations
#[async_trait::async_trait]
pub trait LocalAI: Send + Sync {
    async fn load(&mut self) -> Result<(), LocalAIError>;
    async fn predict_tactic_local(
        &self,
        goal: ExprId,
        context: &ReasoningContext,
        budget: u32,
    ) -> Result<Vec<LocalAIReasoningResult>, LocalAIError>;
    async fn select_premises_local(
        &self,
        goal: ExprId,
        candidates: &[ExprId],
        k: usize,
        context: &ReasoningContext,
    ) -> Result<Vec<ExprId>, LocalAIError>;
    async fn guided_search_local(
        &self,
        goal: ExprId,
        max_depth: usize,
        budget: u32,
        context: &ReasoningContext,
    ) -> Result<Vec<String>, LocalAIError>;
    async fn translate_natural_language_local(
        &self,
        text: &str,
        context: &ReasoningContext,
    ) -> Result<ParsedChronosCommand, LocalAIError>;
}

/// WASM implementation using ONNX Runtime Web
#[cfg(target_arch = "wasm32")]
#[async_trait::async_trait]
impl LocalAI for LocalAIEngine {
    async fn load(&mut self) -> Result<(), LocalAIError> {
        self.load().await
    }

    async fn predict_tactic_local(
        &self,
        goal: ExprId,
        context: &ReasoningContext,
        budget: u32,
    ) -> Result<Vec<LocalAIReasoningResult>, LocalAIError> {
        self.predict_tactic_local(goal, context, budget).await
    }

    async fn select_premises_local(
        &self,
        goal: ExprId,
        candidates: &[ExprId],
        k: usize,
        context: &ReasoningContext,
    ) -> Result<Vec<ExprId>, LocalAIError> {
        self.select_premises_local(goal, candidates, k, context).await
    }

    async fn guided_search_local(
        &self,
        goal: ExprId,
        max_depth: usize,
        budget: u32,
        context: &ReasoningContext,
    ) -> Result<Vec<String>, LocalAIError> {
        self.guided_search_local(goal, max_depth, budget, context).await
    }

    async fn translate_natural_language_local(
        &self,
        text: &str,
        context: &ReasoningContext,
    ) -> Result<ParsedChronosCommand, LocalAIError> {
        self.translate_natural_language_local(text, context).await
    }
}

/// Native mock implementation for testing and development
#[cfg(not(target_arch = "wasm32"))]
pub struct LocalAIEngine {
    config: LocalAIConfig,
    is_loaded: bool,
}

#[cfg(not(target_arch = "wasm32"))]
impl LocalAIEngine {
    /// Create a new local AI engine (native mock)
    pub async fn new(config: LocalAIConfig) -> Result<Self, LocalAIError> {
        Ok(Self {
            config,
            is_loaded: false,
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[async_trait::async_trait]
impl LocalAI for LocalAIEngine {
    async fn load(&mut self) -> Result<(), LocalAIError> {
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        self.is_loaded = true;
        Ok(())
    }

    async fn predict_tactic_local(
        &self,
        _goal: ExprId,
        _context: &ReasoningContext,
        _budget: u32,
    ) -> Result<Vec<LocalAIReasoningResult>, LocalAIError> {
        if !self.is_loaded {
            return Err(LocalAIError::ModelNotLoaded("Model not loaded. Call load() first.".to_string()));
        }
        Ok(vec![
            LocalAIReasoningResult {
                tactic: "simp".to_string(),
                args: vec![],
                confidence: 0.8,
                justification: "Mock: simplify first".to_string(),
                remaining_budget: Some(_budget.saturating_sub(1)),
            },
            LocalAIReasoningResult {
                tactic: "linarith".to_string(),
                args: vec![],
                confidence: 0.7,
                justification: "Mock: try linear arithmetic".to_string(),
                remaining_budget: Some(_budget.saturating_sub(1)),
            },
        ])
    }

    async fn select_premises_local(
        &self,
        _goal: ExprId,
        candidates: &[ExprId],
        k: usize,
        _context: &ReasoningContext,
    ) -> Result<Vec<ExprId>, LocalAIError> {
        if !self.is_loaded {
            return Err(LocalAIError::ModelNotLoaded("Model not loaded. Call load() first.".to_string()));
        }
        Ok(candidates.iter().take(k).cloned().collect())
    }

    async fn guided_search_local(
        &self,
        _goal: ExprId,
        max_depth: usize,
        _budget: u32,
        _context: &ReasoningContext,
    ) -> Result<Vec<String>, LocalAIError> {
        if !self.is_loaded {
            return Err(LocalAIError::ModelNotLoaded("Model not loaded. Call load() first.".to_string()));
        }
        let tactics = ["simp", "linarith", "ring", "field", "norm_num", "rw", "induction", "cases"];
        Ok(tactics.iter().take(max_depth.min(tactics.len())).map(|s| s.to_string()).collect())
    }

    async fn translate_natural_language_local(
        &self,
        text: &str,
        _context: &ReasoningContext,
    ) -> Result<ParsedChronosCommand, LocalAIError> {
        if !self.is_loaded {
            return Err(LocalAIError::ModelNotLoaded("Model not loaded. Call load() first.".to_string()));
        }
        let command = self.heuristic_translate(text);
        Ok(ParsedChronosCommand {
            intent: "local_translate".to_string(),
            command,
            confidence: 0.7,
            entities: vec![],
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl LocalAIEngine {
    fn heuristic_translate(&self, text: &str) -> String {
        let lower = text.to_lowercase();

        if lower.contains("derivative") || lower.contains("d/d") || lower.contains("differentiate") {
            if let Some(var) = self.extract_variable(&lower) {
                return format!("differentiate {} wrt {}",
                    self.extract_expr(&lower, &["derivative of", "differentiate", "d/d"]), var);
            }
        }
        if lower.contains("integral") || lower.contains("∫") || lower.contains("integrate") {
            if let Some(var) = self.extract_variable(&lower) {
                if let Some((lo, hi)) = self.extract_limits(&lower) {
                    return format!("integrate {} {} from {} to {}",
                        self.extract_expr(&lower, &["integral of", "integrate", "∫"]), var, lo, hi);
                }
                return format!("integrate {} {}",
                    self.extract_expr(&lower, &["integral of", "integrate", "∫"]), var);
            }
        }
        if lower.contains("simplify") {
            return format!("simplify {}", self.extract_expr(&lower, &["simplify"]));
        }
        if lower.contains("solve") && lower.contains("for") {
            return format!("solve {} for {}",
                self.extract_expr(&lower, &["solve"]),
                self.extract_variable(&lower).unwrap_or("x".to_string()));
        }
        if lower.contains("prove") {
            return format!("prove {}", self.extract_expr(&lower, &["prove"]));
        }
        if lower.contains("series") || lower.contains("taylor") {
            if let Some(var) = self.extract_variable(&lower) {
                if let Some(center) = self.extract_center(&lower) {
                    if let Some(order) = self.extract_order(&lower) {
                        return format!("series {} at {}={} order {}",
                            self.extract_expr(&lower, &["series", "taylor"]), var, center, order);
                    }
                }
            }
        }
        if lower.contains("limit") {
            if let Some(var) = self.extract_variable(&lower) {
                if let Some(point) = self.extract_point(&lower) {
                    return format!("limit {} as {}->{}",
                        self.extract_expr(&lower, &["limit"]), var, point);
                }
            }
        }
        if lower.contains("groebner") {
            return format!("groebner {}", self.extract_expr(&lower, &["groebner"]));
        }

        text.to_string()
    }

    fn extract_expr(&self, text: &str, prefixes: &[&str]) -> String {
        for prefix in prefixes {
            if let Some(idx) = text.find(prefix) {
                return text[idx + prefix.len()..].trim().to_string();
            }
        }
        text.to_string()
    }

    fn extract_variable(&self, text: &str) -> Option<String> {
        for pattern in ["with respect to ", "for ", "in terms of ", "wrt "] {
            if let Some(idx) = text.find(pattern) {
                let after = &text[idx + pattern.len()..];
                let var = after.split_whitespace().next()?;
                return Some(var.trim_matches(|c: char| !c.is_alphanumeric()).to_string());
            }
        }
        text.split_whitespace()
            .find(|w| w.len() == 1 && w.chars().next().unwrap().is_alphabetic())
            .map(|s| s.to_string())
    }

    fn extract_limits(&self, text: &str) -> Option<(String, String)> {
        if let Some(idx) = text.find("from ") {
            let after = &text[idx + 5..];
            if let Some(to_idx) = after.find(" to ") {
                let lower = after[..to_idx].trim().to_string();
                let upper = after[to_idx + 4..].split_whitespace().next()?.trim().to_string();
                return Some((lower, upper));
            }
        }
        None
    }

    fn extract_center(&self, text: &str) -> Option<String> {
        if let Some(idx) = text.find("at ") {
            let after = &text[idx + 3..];
            if let Some(eq_idx) = after.find('=') {
                return Some(after[..eq_idx].trim().to_string());
            }
        }
        None
    }

    fn extract_order(&self, text: &str) -> Option<usize> {
        if let Some(idx) = text.find("order ") {
            let after = &text[idx + 6..];
            return after.split_whitespace().next()?.parse().ok();
        }
        None
    }

    fn extract_point(&self, text: &str) -> Option<String> {
        for pattern in ["as ", "->", "→", "approaches "] {
            if let Some(idx) = text.find(pattern) {
                let after = &text[idx + pattern.len()..];
                return Some(after.split_whitespace().next()?.trim().to_string());
            }
        }
        None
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
    fn test_local_ai_config_default() {
        let config = LocalAIConfig::default();
        assert_eq!(config.model_type, LocalModelType::Qwen25_05B);
        assert_eq!(config.reasoning_effort, ReasoningEffort::Max);
    }

    #[test]
    fn test_model_info() {
        let phi_info = LocalModelType::Phi35Mini.model_info();
        assert_eq!(phi_info.name, "Phi-3.5-mini");
        assert_eq!(phi_info.size_mb, 2300);

        let qwen_info = LocalModelType::Qwen25_05B.model_info();
        assert_eq!(qwen_info.name, "Qwen2.5-0.5B");
        assert_eq!(qwen_info.size_mb, 300);
    }
}