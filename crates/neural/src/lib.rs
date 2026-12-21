//! Neural augmentation for Chronos: ONNX Runtime, tactic prediction, premise selection,
//! language understanding, multi-AI routing, and LOCAL AI (free, in-browser).
//!
//! This crate provides AI-assisted theorem proving:
//! - Tactic prediction: suggests next tactic given goal state
//! - Premise selection: picks relevant lemmas from library
//! - Guided search: explores proof tree with neural guidance
//! - Language engine: parses natural language math
//! - Multi-AI router: routes to best handler (local → cloud free tiers)
//! - Local AI: runs quantized models (Phi-3.5-mini, Qwen2.5, SmolLM2) in-browser via WebGPU/WASM
//!   ZERO cost, ZERO API keys, ZERO server. Just you and your GPU.
//!
//! Joke: "Neural" because it has neurons (sort of). Actually it's just
//   matrix multiplication in a trench coat.

pub mod onnx;
pub mod quantize;
pub mod tactic_pred;
pub mod premise_sel;
pub mod guided_search;
pub mod language;
pub mod router;
#[cfg(feature = "fable")]
pub mod fable;
#[cfg(feature = "local_ai")]
pub mod local_ai;

use chronos_core::{Expr, ExprId, Interner, SymbolId};
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum NeuralError {
    #[error("Model loading failed: {0}")]
    ModelLoadingFailed(String),
    #[error("Inference failed: {0}")]
    InferenceFailed(String),
    #[error("Quantization failed: {0}")]
    QuantizationFailed(String),
    #[error("Invalid input: {0}")]
    InvalidInput(String),
    #[error(transparent)]
    TacticPredictionFailed(#[from] tactic_pred::TacticPredError),
    #[error(transparent)]
    PremiseSelectionFailed(#[from] premise_sel::PremiseSelError),
    #[error(transparent)]
    GuidedSearchFailed(#[from] guided_search::GuidedSearchError),
    #[error(transparent)]
    LanguageFailed(#[from] language::LanguageError),
    #[cfg(feature = "local_ai")]
    #[error("Local AI error: {0}")]
    LocalAIError(#[from] local_ai::LocalAIError),
}

#[cfg(feature = "local_ai")]
pub use local_ai::ParsedChronosCommand;
#[cfg(feature = "local_ai")]
pub use local_ai::LocalAI;

/// Main neural engine orchestrating all AI components
pub struct NeuralEngine {
    interner: Arc<Interner>,
    tactic_predictor: tactic_pred::TacticPredictor,
    premise_selector: premise_sel::PremiseSelector,
    guided_search: guided_search::GuidedSearch,
    language: language::LanguageEngine,
    router: router::MultiAiRouter,
    #[cfg(feature = "local_ai")]
    local_ai: Option<Box<dyn LocalAI>>,
}

impl NeuralEngine {
    pub fn new(interner: Arc<Interner>) -> Result<Self, NeuralError> {
        let language_engine = language::LanguageEngine::new(Arc::clone(&interner))?;
        let router = router::MultiAiRouter::new(Arc::clone(&interner))?;

        Ok(Self {
            interner: Arc::clone(&interner),
            tactic_predictor: tactic_pred::TacticPredictor::new(Arc::clone(&interner))?,
            premise_selector: premise_sel::PremiseSelector::new(Arc::clone(&interner))?,
            guided_search: guided_search::GuidedSearch::new(Arc::clone(&interner))?,
            language: language_engine,
            router,
            #[cfg(feature = "local_ai")]
            local_ai: None,
        })
    }

    /// Initialize the local AI engine (free, runs in-browser via WebGPU/WASM)
    ///
    /// Loads a quantized ONNX model for in-browser inference.
    /// On native targets, uses a mock implementation for testing.
    #[cfg(feature = "local_ai")]
    pub async fn init_local_ai(&mut self, config: local_ai::LocalAIConfig) -> Result<(), NeuralError> {
        let mut engine = local_ai::LocalAIEngine::new(config).await?;
        engine.load().await?;
        self.local_ai = Some(Box::new(engine));
        Ok(())
    }

    pub async fn load_language_model(&mut self, model_path: &str, tokenizer_path: &str) -> Result<(), NeuralError> {
        self.language.load_model(model_path, tokenizer_path).await.map_err(NeuralError::from)
    }

    pub fn parse_natural_language(&self, text: &str) -> Result<language::ParsedCommand, NeuralError> {
        self.language.parse(text).map_err(NeuralError::from)
    }

    /// Predict tactics using local AI (free, runs in-browser)
    #[cfg(feature = "local_ai")]
    pub async fn predict_tactic_local(
        &self,
        goal: ExprId,
        context: &chronos_core::ReasoningContext,
        budget: u32,
    ) -> Result<Vec<local_ai::LocalAIReasoningResult>, NeuralError> {
        if let Some(ref engine) = self.local_ai {
            engine.predict_tactic_local(goal, context, budget).await.map_err(NeuralError::LocalAIError)
        } else {
            Err(NeuralError::LocalAIError(local_ai::LocalAIError::ModelNotLoaded(
                "Local AI not initialized. Call init_local_ai() first.".to_string()
            )))
        }
    }

    /// Select premises using local AI
    #[cfg(feature = "local_ai")]
    pub async fn select_premises_local(
        &self,
        goal: ExprId,
        candidates: &[ExprId],
        k: usize,
        context: &chronos_core::ReasoningContext,
    ) -> Result<Vec<ExprId>, NeuralError> {
        if let Some(ref engine) = self.local_ai {
            engine.select_premises_local(goal, candidates, k, context).await.map_err(NeuralError::LocalAIError)
        } else {
            Err(NeuralError::LocalAIError(local_ai::LocalAIError::ModelNotLoaded(
                "Local AI not initialized. Call init_local_ai() first.".to_string()
            )))
        }
    }

    /// Guided search using local AI
    #[cfg(feature = "local_ai")]
    pub async fn guided_search_local(
        &self,
        goal: ExprId,
        max_depth: usize,
        budget: u32,
        context: &chronos_core::ReasoningContext,
    ) -> Result<Vec<String>, NeuralError> {
        if let Some(ref engine) = self.local_ai {
            engine.guided_search_local(goal, max_depth, budget, context).await.map_err(NeuralError::LocalAIError)
        } else {
            Err(NeuralError::LocalAIError(local_ai::LocalAIError::ModelNotLoaded(
                "Local AI not initialized. Call init_local_ai() first.".to_string()
            )))
        }
    }

    /// Translate natural language to Chronos command using local AI
    #[cfg(feature = "local_ai")]
    pub async fn translate_natural_language_local(
        &self,
        text: &str,
        context: &chronos_core::ReasoningContext,
    ) -> Result<local_ai::ParsedChronosCommand, NeuralError> {
        if let Some(ref engine) = self.local_ai {
            engine.translate_natural_language_local(text, context).await.map_err(NeuralError::LocalAIError)
        } else {
            Err(NeuralError::LocalAIError(local_ai::LocalAIError::ModelNotLoaded(
                "Local AI not initialized. Call init_local_ai() first.".to_string()
            )))
        }
    }

    /// Route through multiple AIs, get best Chronos command
    pub async fn route_and_translate(&self, text: &str) -> Result<router::RouterResult, crate::router::RouterError> {
        self.router.route(text).await
    }

    /// Set routing strategy
    pub fn set_routing_strategy(&mut self, strategy: router::RoutingStrategy) {
        self.router.set_strategy(strategy);
    }

    pub fn list_ai_handlers(&self) -> Vec<router::HandlerInfo> {
        self.router.list_handlers()
    }

    pub fn predict_tactic(&self, goal: ExprId, context: &[ExprId]) -> Result<Vec<(String, f32)>, NeuralError> {
        self.tactic_predictor.predict(goal, context).map_err(NeuralError::from)
    }

    pub fn select_premises(&self, goal: ExprId, candidates: &[ExprId], k: usize) -> Result<Vec<ExprId>, NeuralError> {
        self.premise_selector.select(goal, candidates, k).map_err(NeuralError::from)
    }

    pub fn guided_search(&self, goal: ExprId, max_depth: usize) -> Result<Vec<String>, NeuralError> {
        self.guided_search.search(goal, max_depth).map_err(NeuralError::from)
    }
}

/// Configuration for neural models
#[derive(Debug, Clone)]
pub struct NeuralConfig {
    pub model_path: String,
    pub quantized: bool,
    pub use_gpu: bool,
    pub batch_size: usize,
}

impl Default for NeuralConfig {
    fn default() -> Self {
        Self {
            model_path: "models/".to_string(),
            quantized: true,
            use_gpu: false,
            batch_size: 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_neural_engine_creation() {
        let interner = Arc::new(Interner::new());
        let engine = NeuralEngine::new(interner).unwrap();
        let handlers = engine.list_ai_handlers();
        assert!(handlers.iter().any(|h| h.name == "pattern_parser"));
    }
}