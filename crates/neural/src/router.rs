//! Multi-AI Router: Routes prompts to specialized handlers, translates to Chronos
//!
//! This module implements a fallback chain for natural language math processing:
//! 1. Pattern parser (fast, always works, no ML)
//! 2. Local AI (free, in-browser, WebGPU/WASM)
//! 3. Cloud free tiers (Colab, Kaggle, HF, GitHub Models, TogetherAI, Replicate)
//!
//! The router picks the best available handler based on intent and availability.
//! Zero cost is the goal — cloud tiers are only used when local isn't enough.
//!
//! Joke: It's a router, not a rowter — it doesn't make coffee, just routes requests.

use chronos_core::{Expr, ExprId, Interner, SymbolId};
use std::sync::Arc;
use std::collections::HashMap;
use thiserror::Error;
use async_trait::async_trait;
use crate::{language, NeuralError};

#[derive(Debug, Error)]
pub enum RouterError {
    #[error("No handler for intent: {0}")]
    NoHandler(String),
    #[error("Handler failed: {0}")]
    HandlerFailed(String),
    #[error("Translation failed: {0}")]
    TranslationFailed(String),
    #[error("Aggregation failed: {0}")]
    AggregationFailed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum HandlerType {
    /// Fast regex-based parser (always available, no ML)
    PatternParser,
    /// Local quantized model: Phi-3.5-mini (general math)
    Phi35Mini,
    /// Local quantized model: CodeLlama (code synthesis)
    CodeLlama,
    /// Local quantized model: MathBERT (math language)
    MathBERT,
    /// Local quantized model: SciBERT (scientific)
    SciBERT,
    /// Google Colab free GPU (cloud fallback)
    Colab,
    /// Kaggle Kernels free GPU (cloud fallback)
    Kaggle,
    /// Hugging Face Inference API (cloud fallback)
    HuggingFace,
    /// GitHub Models free preview (cloud fallback)
    GitHubModels,
    /// Together.ai free tier (cloud fallback)
    TogetherAI,
    /// Replicate free tier (cloud fallback)
    Replicate,
    /// User-defined custom handler
    Custom(String),
}

#[derive(Debug, Clone)]
pub struct HandlerConfig {
    pub handler_type: HandlerType,
    pub model_path: Option<String>,
    pub tokenizer_path: Option<String>,
    pub enabled: bool,
    pub priority: u32,  // Lower = higher priority
    pub specialties: Vec<String>, // e.g., ["calculus", "algebra", "proofs"]
}

impl Default for HandlerConfig {
    fn default() -> Self {
        Self {
            handler_type: HandlerType::PatternParser,
            model_path: None,
            tokenizer_path: None,
            enabled: true,
            priority: 0,
            specialties: vec![],
        }
    }
}

#[async_trait]
pub trait AiHandler: Send + Sync {
    fn name(&self) -> &str;
    fn can_handle(&self, intent: &language::MathIntent) -> bool;
    async fn handle(&self, text: &str, intent: &language::MathIntent) -> Result<HandlerResponse, RouterError>;
    fn specialties(&self) -> Vec<String>;
    fn priority(&self) -> u32 { 100 }
}

#[derive(Debug, Clone)]
pub struct HandlerResponse {
    pub handler_name: String,
    pub intent: language::MathIntent,
    pub confidence: f32,
    pub chronos_command: Option<String>,
    pub explanation: Option<String>,
    pub alternatives: Vec<String>,
    pub metadata: HashMap<String, String>,
}

struct PatternHandler {
    parser: language::PatternParser,
    extractor: language::EntityExtractor,
}

impl AiHandler for PatternHandler {
    fn name(&self) -> &str { "pattern_parser" }

    fn can_handle(&self, _intent: &language::MathIntent) -> bool { true }

    fn handle(&self, text: &str, intent: &language::MathIntent) -> Result<HandlerResponse, RouterError> {
        let cmd = language::ParsedCommand {
            intent: intent.clone(),
            confidence: 0.85,
            original_text: text.to_string(),
            entities: self.extractor.extract(text),
        };

        let chronos_cmd = language::command_to_chronos(&cmd)
            .map_err(|e| RouterError::TranslationFailed(e.to_string()))?;

        Ok(HandlerResponse {
            handler_name: self.name().to_string(),
            intent: intent.clone(),
            confidence: cmd.confidence,
            chronos_command: Some(chronos_cmd),
            explanation: Some(format!("Parsed via pattern matching: {}", chronos_cmd)),
            alternatives: vec![],
            metadata: HashMap::new(),
        })
    }

    fn specialties(&self) -> Vec<String> { vec!["all".to_string()] }
}

/// Mock handlers for other AI types (would be implemented with actual models)
struct Phi35MiniHandler {
    model_path: Option<String>,
    priority: u32,
}

impl Phi35MiniHandler {
    fn new() -> Self {
        Self {
            model_path: std::env::var("PHI35_MINI_MODEL_PATH").ok(),
            priority: 5,
        }
    }
}

/// Cloud backend handler for Google Colab
/// Uses Colab's free GPU runtime via notebook API or direct HTTP calls
#[cfg(feature = "fable")]
struct ColabHandler {
    notebook_url: Option<String>,
    api_key: Option<String>,
    client: reqwest::Client,
    priority: u32,
}

impl AiHandler for ColabHandler {
    fn name(&self) -> &str { "colab" }

    fn can_handle(&self, intent: &language::MathIntent) -> bool {
        matches!(intent,
            language::MathIntent::Differentiate { .. } |
            language::MathIntent::Integrate { .. } |
            language::MathIntent::Solve { .. } |
            language::MathIntent::Simplify { .. } |
            language::MathIntent::Prove { .. } |
            language::MathIntent::Groebner { .. } |
            language::MathIntent::Series { .. }
        )
    }

    async fn handle(&self, text: &str, intent: &language::MathIntent) -> Result<HandlerResponse, RouterError> {
        if self.notebook_url.is_none() && self.api_key.is_none() {
            return Err(RouterError::HandlerFailed(
                "Colab not configured: set COLAB_NOTEBOOK_URL or COLAB_API_KEY".to_string()
            ));
        }

        let cmd = language::ParsedCommand {
            intent: intent.clone(),
            confidence: 0.95,
            original_text: text.to_string(),
            entities: vec![],
        };

        let chronos_cmd = language::command_to_chronos(&cmd)
            .map_err(|e| RouterError::TranslationFailed(e.to_string()))?;

        if let Some(url) = &self.notebook_url {
            self.call_colab_notebook(url, &cmd).await
        } else {
            Err(RouterError::HandlerFailed("Colab notebook URL not configured".to_string()))
        }
    }

    fn specialties(&self) -> Vec<String> { vec!["calculus".to_string(), "algebra".to_string(), "proofs".to_string(), "groebner".to_string()] }
    fn priority(&self) -> u32 { self.priority }
}

#[cfg(feature = "fable")]
impl ColabHandler {
    fn new() -> Self {
        Self {
            notebook_url: std::env::var("COLAB_NOTEBOOK_URL").ok(),
            api_key: std::env::var("COLAB_API_KEY").ok(),
            client: reqwest::Client::new(),
            priority: 10,
        }
    }

    async fn call_colab_notebook(&self, _url: &str, _cmd: &language::ParsedCommand) -> Result<HandlerResponse, RouterError> {
        Err(RouterError::HandlerFailed("Colab integration not implemented".to_string()))
    }
}

/// Cloud handler for Kaggle Kernels
/// Free GPU (P100/T4) with 30h/week limit
#[cfg(feature = "fable")]
struct KaggleHandler {
    username: Option<String>,
    api_token: Option<String>,
    client: reqwest::Client,
    priority: u32,
}

impl AiHandler for KaggleHandler {
    fn name(&self) -> &str { "kaggle" }

    fn can_handle(&self, intent: &language::MathIntent) -> bool {
        matches!(intent,
            language::MathIntent::Differentiate { .. } |
            language::MathIntent::Integrate { .. } |
            language::MathIntent::Solve { .. } |
            language::MathIntent::Simplify { .. } |
            language::MathIntent::Groebner { .. }
        )
    }

    async fn handle(&self, text: &str, intent: &language::MathIntent) -> Result<HandlerResponse, RouterError> {
        if self.api_token.is_none() {
            return Err(RouterError::HandlerFailed(
                "Kaggle not configured: set KAGGLE_API_TOKEN".to_string()
            ));
        }

        let cmd = language::ParsedCommand {
            intent: intent.clone(),
            confidence: 0.94,
            original_text: text.to_string(),
            entities: vec![],
        };

        let chronos_cmd = language::command_to_chronos(&cmd)
            .map_err(|e| RouterError::TranslationFailed(e.to_string()))?;

        Err(RouterError::HandlerFailed("Kaggle integration not implemented".to_string()))
    }

    fn specialties(&self) -> Vec<String> { vec!["calculus".to_string(), "algebra".to_string(), "groebner".to_string()] }
    fn priority(&self) -> u32 { self.priority }
}

#[cfg(feature = "fable")]
impl KaggleHandler {
    fn new() -> Self {
        Self {
            username: std::env::var("KAGGLE_USERNAME").ok(),
            api_token: std::env::var("KAGGLE_API_TOKEN").ok(),
            client: reqwest::Client::new(),
            priority: 20,
        }
    }
}

/// Hugging Face Inference API handler
/// Free tier: 30k requests/month, GPUs available
#[cfg(feature = "fable")]
struct HuggingFaceHandler {
    api_token: Option<String>,
    client: reqwest::Client,
    model: String,
    priority: u32,
}

impl AiHandler for HuggingFaceHandler {
    fn name(&self) -> &str { "huggingface" }

    fn can_handle(&self, intent: &language::MathIntent) -> bool {
        matches!(intent,
            language::MathIntent::Differentiate { .. } |
            language::MathIntent::Integrate { .. } |
            language::MathIntent::Solve { .. } |
            language::MathIntent::Simplify { .. } |
            language::MathIntent::Translate { .. }
        )
    }

    async fn handle(&self, text: &str, intent: &language::MathIntent) -> Result<HandlerResponse, RouterError> {
        if self.api_token.is_none() {
            return Err(RouterError::HandlerFailed(
                "Hugging Face not configured: set HF_API_TOKEN".to_string()
            ));
        }

        let cmd = language::ParsedCommand {
            intent: intent.clone(),
            confidence: 0.9,
            original_text: text.to_string(),
            entities: vec![],
        };

        let chronos_cmd = language::command_to_chronos(&cmd)
            .map_err(|e| RouterError::TranslationFailed(e.to_string()))?;

        Err(RouterError::HandlerFailed("Hugging Face integration not implemented".to_string()))
    }

    fn specialties(&self) -> Vec<String> { vec!["translation".to_string(), "calculus".to_string(), "algebra".to_string()] }
    fn priority(&self) -> u32 { self.priority }
}

#[cfg(feature = "fable")]
impl HuggingFaceHandler {
    fn new(model: Option<String>) -> Self {
        Self {
            api_token: std::env::var("HF_API_TOKEN").ok(),
            client: reqwest::Client::new(),
            model: model.unwrap_or_else(|| "microsoft/Phi-3.5-mini-instruct".to_string()),
            priority: 30,
        }
    }
}

/// GitHub Models (free preview) handler
#[cfg(feature = "fable")]
struct GitHubModelsHandler {
    token: Option<String>,
    client: reqwest::Client,
    priority: u32,
}

impl AiHandler for GitHubModelsHandler {
    fn name(&self) -> &str { "github_models" }
    fn can_handle(&self, _intent: &language::MathIntent) -> bool { true }
    async fn handle(&self, _text: &str, _intent: &language::MathIntent) -> Result<HandlerResponse, RouterError> {
        if self.token.is_none() {
            return Err(RouterError::HandlerFailed(
                "GitHub Models not configured: set GITHUB_TOKEN".to_string()
            ));
        }
        Err(RouterError::HandlerFailed("GitHub Models integration not implemented".to_string()))
    }
    fn specialties(&self) -> Vec<String> { vec!["general".to_string()] }
    fn priority(&self) -> u32 { self.priority }
}

#[cfg(feature = "fable")]
impl GitHubModelsHandler {
    fn new() -> Self {
        Self {
            token: std::env::var("GITHUB_TOKEN").ok(),
            client: reqwest::Client::new(),
            priority: 40,
        }
    }
}

/// Together.ai handler (free tier: $1 credit = ~1M tokens)
#[cfg(feature = "fable")]
struct TogetherAIHandler {
    api_key: Option<String>,
    client: reqwest::Client,
    priority: u32,
}

impl AiHandler for TogetherAIHandler {
    fn name(&self) -> &str { "together_ai" }
    fn can_handle(&self, _intent: &language::MathIntent) -> bool { true }
    async fn handle(&self, _text: &str, _intent: &language::MathIntent) -> Result<HandlerResponse, RouterError> {
        if self.api_key.is_none() {
            return Err(RouterError::HandlerFailed(
                "Together.ai not configured: set TOGETHER_API_KEY".to_string()
            ));
        }
        Err(RouterError::HandlerFailed("Together.ai integration not implemented".to_string()))
    }
    fn specialties(&self) -> Vec<String> { vec!["general".to_string()] }
    fn priority(&self) -> u32 { self.priority }
}

#[cfg(feature = "fable")]
impl TogetherAIHandler {
    fn new() -> Self {
        Self {
            api_key: std::env::var("TOGETHER_API_KEY").ok(),
            client: reqwest::Client::new(),
            priority: 50,
        }
    }
}

/// Replicate handler (free tier available)
#[cfg(feature = "fable")]
struct ReplicateHandler {
    api_token: Option<String>,
    client: reqwest::Client,
    priority: u32,
}

impl AiHandler for ReplicateHandler {
    fn name(&self) -> &str { "replicate" }
    fn can_handle(&self, _intent: &language::MathIntent) -> bool { true }
    async fn handle(&self, _text: &str, _intent: &language::MathIntent) -> Result<HandlerResponse, RouterError> {
        if self.api_token.is_none() {
            return Err(RouterError::HandlerFailed(
                "Replicate not configured: set REPLICATE_API_TOKEN".to_string()
            ));
        }
        Err(RouterError::HandlerFailed("Replicate integration not implemented".to_string()))
    }
    fn specialties(&self) -> Vec<String> { vec!["general".to_string()] }
    fn priority(&self) -> u32 { self.priority }
}

#[cfg(feature = "fable")]
impl ReplicateHandler {
    fn new() -> Self {
        Self {
            api_token: std::env::var("REPLICATE_API_TOKEN").ok(),
            client: reqwest::Client::new(),
            priority: 60,
        }
    }
}

impl AiHandler for Phi35MiniHandler {
    fn name(&self) -> &str { "phi35_mini" }

    fn can_handle(&self, intent: &language::MathIntent) -> bool {
        matches!(intent,
            language::MathIntent::Differentiate { .. } |
            language::MathIntent::Integrate { .. } |
            language::MathIntent::Solve { .. } |
            language::MathIntent::Simplify { .. } |
            language::MathIntent::Prove { .. }
        )
    }

    async fn handle(&self, text: &str, intent: &language::MathIntent) -> Result<HandlerResponse, RouterError> {
        if self.model_path.is_none() {
            return Err(RouterError::HandlerFailed(
                "Phi-3.5-mini not configured: set model_path".to_string()
            ));
        }
        Err(RouterError::HandlerFailed("Phi-3.5-mini ONNX integration not implemented".to_string()))
    }

    fn specialties(&self) -> Vec<String> { vec!["calculus".to_string(), "algebra".to_string(), "proofs".to_string()] }
    fn priority(&self) -> u32 { self.priority }
}

struct CodeLlamaHandler {
    model_path: Option<String>,
    priority: u32,
}

impl AiHandler for CodeLlamaHandler {
    fn name(&self) -> &str { "codellama" }

    fn can_handle(&self, intent: &language::MathIntent) -> bool {
        matches!(intent,
            language::MathIntent::Solve { .. } |
            language::MathIntent::Groebner { .. }
        )
    }

    async fn handle(&self, text: &str, intent: &language::MathIntent) -> Result<HandlerResponse, RouterError> {
        if self.model_path.is_none() {
            return Err(RouterError::HandlerFailed(
                "CodeLlama not configured: set model_path".to_string()
            ));
        }
        Err(RouterError::HandlerFailed("CodeLlama ONNX integration not implemented".to_string()))
    }

    fn specialties(&self) -> Vec<String> { vec!["programming".to_string(), "algorithms".to_string()] }
    fn priority(&self) -> u32 { self.priority }
}

impl CodeLlamaHandler {
    fn new() -> Self {
        Self {
            model_path: std::env::var("CODELLAMA_MODEL_PATH").ok(),
            priority: 15,
        }
    }
}

/// Router that distributes to multiple AIs and aggregates results
pub struct MultiAiRouter {
    interner: Arc<Interner>,
    language_engine: language::LanguageEngine,
    handlers: Vec<Box<dyn AiHandler>>,
    routing_strategy: RoutingStrategy,
}

#[derive(Debug, Clone, Copy)]
pub enum RoutingStrategy {
    BestSingle,      // Use highest confidence handler
    Consensus,       // Require agreement between handlers
    Ensemble,        // Combine all responses
    SpecialtyFirst,  // Route to specialty handler first, fallback to general
    Parallel,        // Run all, pick best
}

impl MultiAiRouter {
    pub fn new(interner: Arc<Interner>) -> Result<Self, NeuralError> {
        let language_engine = language::LanguageEngine::new(Arc::clone(&interner))?;

        let mut handlers: Vec<Box<dyn AiHandler>> = vec![
            Box::new(PatternHandler {
                parser: language::PatternParser::new(),
                extractor: language::EntityExtractor::new(),
            }),
            Box::new(Phi35MiniHandler::new()),
            Box::new(CodeLlamaHandler::new()),
            #[cfg(feature = "fable")]
            Box::new(ColabHandler::new()),
            #[cfg(feature = "fable")]
            Box::new(KaggleHandler::new()),
            #[cfg(feature = "fable")]
            Box::new(HuggingFaceHandler::new(None)),
            #[cfg(feature = "fable")]
            Box::new(GitHubModelsHandler::new()),
            #[cfg(feature = "fable")]
            Box::new(TogetherAIHandler::new()),
            #[cfg(feature = "fable")]
            Box::new(ReplicateHandler::new()),
        ];

        // Sort by priority (lower = higher priority)
        handlers.sort_by_key(|h| h.priority());

        Ok(Self {
            interner,
            language_engine,
            handlers,
            routing_strategy: RoutingStrategy::SpecialtyFirst,
        })
    }

    pub fn add_handler(&mut self, handler: Box<dyn AiHandler>) {
        self.handlers.push(handler);
    }

    pub fn set_strategy(&mut self, strategy: RoutingStrategy) {
        self.routing_strategy = strategy;
    }

    /// Main entry: route prompt through multiple AIs, get Chronos command
    pub async fn route(&self, text: &str) -> Result<RouterResult, RouterError> {
        // Step 1: Parse intent using language engine
        let parsed = self.language_engine.parse(text)
            .map_err(|e| RouterError::HandlerFailed(e.to_string()))?;

        let intent = &parsed.intent;

        // Step 2: Find capable handlers
        let capable_handlers: Vec<_> = self.handlers.iter()
            .filter(|h| h.can_handle(intent))
            .collect();

        if capable_handlers.is_empty() {
            return Err(RouterError::NoHandler(format!("No handler for {:?}", intent)));
        }

        // Step 3: Route based on strategy
        let responses = match self.routing_strategy {
            RoutingStrategy::BestSingle => self.route_best_single(text, intent, &capable_handlers).await?,
            RoutingStrategy::Consensus => self.route_consensus(text, intent, &capable_handlers).await?,
            RoutingStrategy::Ensemble => self.route_ensemble(text, intent, &capable_handlers).await?,
            RoutingStrategy::SpecialtyFirst => self.route_specialty_first(text, intent, &capable_handlers).await?,
            RoutingStrategy::Parallel => self.route_parallel(text, intent, &capable_handlers).await?,
        };

        // Step 4: Aggregate and translate to Chronos
        self.aggregate(responses, parsed)
    }

    async fn route_best_single(&self, text: &str, intent: &language::MathIntent, handlers: &[&Box<dyn AiHandler>]) -> Result<Vec<HandlerResponse>, RouterError> {
        let mut best: Option<HandlerResponse> = None;
        for handler in handlers {
            let resp = handler.handle(text, intent).await?;
            if best.is_none() || resp.confidence > best.as_ref().unwrap().confidence {
                best = Some(resp);
            }
        }
        Ok(best.into_iter().collect())
    }

    async fn route_consensus(&self, text: &str, intent: &language::MathIntent, handlers: &[&Box<dyn AiHandler>]) -> Result<Vec<HandlerResponse>, RouterError> {
        let mut responses = Vec::new();
        for handler in handlers {
            responses.push(handler.handle(text, intent).await?);
        }

        // Check if all agree on same Chronos command
        let commands: Vec<_> = responses.iter().filter_map(|r| r.chronos_command.clone()).collect();
        if commands.len() >= 2 && commands.windows(2).all(|w| w[0] == w[1]) {
            // Consensus reached
            Ok(responses)
        } else {
            // No consensus - return all for manual resolution
            Ok(responses)
        }
    }

    async fn route_ensemble(&self, text: &str, intent: &language::MathIntent, handlers: &[&Box<dyn AiHandler>]) -> Result<Vec<HandlerResponse>, RouterError> {
        let mut responses = Vec::new();
        for handler in handlers {
            responses.push(handler.handle(text, intent).await?);
        }
        Ok(responses)
    }

    async fn route_specialty_first(&self, text: &str, intent: &language::MathIntent, handlers: &[&Box<dyn AiHandler>]) -> Result<Vec<HandlerResponse>, RouterError> {
        // First try specialty handlers (non-pattern)
        let specialty: Vec<_> = handlers.iter().filter(|h| h.name() != "pattern_parser").collect();

        if !specialty.is_empty() {
            for handler in specialty {
                let resp = handler.handle(text, intent).await?;
                if resp.confidence > 0.8 {
                    return Ok(vec![resp]);
                }
            }
        }

        // Fallback to pattern parser
        if let Some(pattern) = handlers.iter().find(|h| h.name() == "pattern_parser") {
            Ok(vec![pattern.handle(text, intent).await?])
        } else {
            Ok(vec![handlers[0].handle(text, intent).await?])
        }
    }

    async fn route_parallel(&self, text: &str, intent: &language::MathIntent, handlers: &[&Box<dyn AiHandler>]) -> Result<Vec<HandlerResponse>, RouterError> {
        let mut responses = Vec::new();
        for handler in handlers {
            responses.push(handler.handle(text, intent).await?);
        }
        Ok(responses)
    }

    fn aggregate(&self, responses: Vec<HandlerResponse>, original: language::ParsedCommand) -> Result<RouterResult, RouterError> {
        if responses.is_empty() {
            return Err(RouterError::AggregationFailed("No responses".to_string()));
        }

        // Pick best response
        let best_idx = responses.iter()
            .enumerate()
            .max_by(|a, b| a.1.confidence.partial_cmp(&b.1.confidence).unwrap())
            .map(|(i, _)| i)
            .unwrap();

        let best = responses[best_idx].clone();
        let chronos_command = best.chronos_command.clone()
            .ok_or_else(|| RouterError::TranslationFailed("No Chronos command generated".to_string()))?;

        Ok(RouterResult {
            original_text: original.original_text,
            detected_intent: original.intent,
            selected_handler: best.handler_name.clone(),
            confidence: best.confidence,
            chronos_command,
            all_responses: responses,
            explanation: best.explanation.clone(),
            alternatives: best.alternatives.clone(),
        })
    }

    pub fn list_handlers(&self) -> Vec<HandlerInfo> {
        self.handlers.iter().map(|h| HandlerInfo {
            name: h.name().to_string(),
            specialties: h.specialties().to_vec(),
        }).collect()
    }
}

#[derive(Debug, Clone)]
pub struct RouterResult {
    pub original_text: String,
    pub detected_intent: language::MathIntent,
    pub selected_handler: String,
    pub confidence: f32,
    pub chronos_command: String,
    pub all_responses: Vec<HandlerResponse>,
    pub explanation: Option<String>,
    pub alternatives: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct HandlerInfo {
    pub name: String,
    pub specialties: Vec<String>,
}

/// High-level: Natural language → Chronos execution
pub async fn process_natural_language(
    router: &MultiAiRouter,
    engine: &mut crate::NeuralEngine,
    text: &str,
) -> Result<RouterResult, RouterError> {
    let result = router.route(text)?;

    // Execute the Chronos command if needed
    // (would call engine methods here)

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_router_creation() {
        let interner = Arc::new(Interner::new());
        let router = MultiAiRouter::new(Arc::clone(&interner)).unwrap();
        let handlers = router.list_handlers();
        assert!(handlers.iter().any(|h| h.name == "pattern_parser"));
    }

    #[test]
    fn test_routing() {
        let interner = Arc::new(Interner::new());
        let router = MultiAiRouter::new(Arc::clone(&interner)).unwrap();

        let result = router.route("differentiate x^2 with respect to x").unwrap();
        assert!(result.chronos_command.contains("differentiate"));
        assert!(result.confidence > 0.8);
    }

    #[test]
    fn test_specialty_routing() {
        let interner = Arc::new(Interner::new());
        let mut router = MultiAiRouter::new(Arc::clone(&interner)).unwrap();
        router.set_strategy(RoutingStrategy::SpecialtyFirst);

        let result = router.route("integrate x*e^x from 0 to 1").unwrap();
        assert!(result.chronos_command.contains("integrate"));
    }
}