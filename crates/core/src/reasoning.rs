//! Reasoning context for multi-step proofs and Fable integration

use crate::{CoreError, ExprId, SymbolId, Interner};
use std::collections::HashMap;
use std::sync::Arc;
use bincode::{Encode, Decode};
use serde::{Deserialize, Serialize};

#[cfg(feature = "fable")]
use lru::LruCache;

/// A step in a proof or reasoning chain
#[derive(Debug, Clone, Serialize, Deserialize, Encode, Decode)]
pub struct ProofStep {
    pub step_number: usize,
    pub tactic: String,
    pub description: String,
    pub before: Option<ExprId>,
    pub after: Option<ExprId>,
    pub justification: String,
    pub confidence: f32,
}

/// Context for multi-step reasoning, with optional Fable integration
#[derive(Debug)]
pub struct ReasoningContext {
    /// Proof steps taken so far
    pub steps: Vec<ProofStep>,
    /// Current hypotheses (assumptions available for reasoning)
    pub hypotheses: HashMap<SymbolId, ExprId>,
    /// Optional Fable reasoning budget (max steps/tokens)
    pub fable_reasoning_budget: Option<u32>,
    /// Memoization cache for expensive computations
    #[cfg(feature = "fable")]
    cache: LruCache<ExprId, ExprId>,
    #[cfg(not(feature = "fable"))]
    cache: HashMap<ExprId, ExprId>,
    /// Maximum cache size
    max_cache_size: usize,
    /// Reference to interner for expression management
    interner: Arc<Interner>,
}

impl ReasoningContext {
    /// Create a new reasoning context
    pub fn new(interner: Arc<Interner>) -> Self {
        Self {
            steps: Vec::new(),
            hypotheses: HashMap::new(),
            fable_reasoning_budget: None,
            #[cfg(feature = "fable")]
            cache: LruCache::new(std::num::NonZeroUsize::new(1024).unwrap()),
            #[cfg(not(feature = "fable"))]
            cache: HashMap::with_capacity(1024),
            max_cache_size: 1024,
            interner,
        }
    }

    /// Create a new reasoning context with a specific cache size
    pub fn with_cache_size(interner: Arc<Interner>, max_cache_size: usize) -> Self {
        let mut ctx = Self::new(interner);
        ctx.max_cache_size = max_cache_size;
        #[cfg(feature = "fable")]
        {
            ctx.cache = LruCache::new(std::num::NonZeroUsize::new(max_cache_size).unwrap());
        }
        #[cfg(not(feature = "fable"))]
        {
            ctx.cache = HashMap::with_capacity(max_cache_size);
        }
        ctx
    }

    /// Set the Fable reasoning budget (max steps or tokens)
    pub fn with_budget(mut self, budget: u32) -> Self {
        self.fable_reasoning_budget = Some(budget);
        self
    }

    /// Get the current reasoning budget
    pub fn budget(&self) -> Option<u32> {
        self.fable_reasoning_budget
    }

    /// Check if budget is exhausted
    pub fn is_budget_exhausted(&self) -> bool {
        if let Some(budget) = self.fable_reasoning_budget {
            self.steps.len() as u32 >= budget
        } else {
            false
        }
    }

    /// Add a proof step to the context
    pub fn add_step(&mut self, step: ProofStep) {
        self.steps.push(step);
    }

    /// Add a hypothesis (assumption) to the context
    pub fn add_hypothesis(&mut self, symbol: SymbolId, expr: ExprId) {
        self.hypotheses.insert(symbol, expr);
    }

    /// Get a hypothesis by symbol
    pub fn get_hypothesis(&self, symbol: &SymbolId) -> Option<ExprId> {
        self.hypotheses.get(symbol).copied()
    }

    /// Get cached result for an expression
    pub fn get_cached(&mut self, expr: ExprId) -> Option<ExprId> {
        self.cache.get(&expr).copied()
    }

    /// Memoize a computation result
    pub fn memoize(&mut self, input: ExprId, output: ExprId) {
        if self.cache.len() >= self.max_cache_size {
            // Simple eviction for non-LRU cache
            #[cfg(not(feature = "fable"))]
            {
                if self.cache.len() >= self.max_cache_size {
                    // Remove a random entry (first one)
                    if let Some(key) = self.cache.keys().next().copied() {
                        self.cache.remove(&key);
                    }
                }
            }
        }
        #[cfg(feature = "fable")]
        {
            self.cache.put(input, output);
        }
        #[cfg(not(feature = "fable"))]
        {
            self.cache.insert(input, output);
        }
    }

    /// Clear the cache
    pub fn clear_cache(&mut self) {
        #[cfg(feature = "fable")]
        {
            self.cache.clear();
        }
        #[cfg(not(feature = "fable"))]
        {
            self.cache.clear();
        }
    }

    /// Get the number of steps taken
    pub fn step_count(&self) -> usize {
        self.steps.len()
    }

    /// Get the interner reference
    pub fn interner(&self) -> &Arc<Interner> {
        &self.interner
    }

    /// Get a summary of the reasoning context
    pub fn summary(&self) -> String {
        format!(
            "ReasoningContext: {} steps, {} hypotheses, budget: {:?}, cache: {}/{}",
            self.steps.len(),
            self.hypotheses.len(),
            self.fable_reasoning_budget,
            self.cache.len(),
            self.max_cache_size
        )
    }
}

/// Result of a Fable-guided reasoning step
#[derive(Debug, Clone)]
pub struct FableReasoningResult {
    /// The tactic or action Fable suggested
    pub tactic: String,
    /// Arguments for the tactic
    pub args: Vec<String>,
    /// Confidence in the suggestion (0.0 - 1.0)
    pub confidence: f32,
    /// Human-readable justification
    pub justification: String,
    /// Remaining reasoning budget after this step
    pub remaining_budget: Option<u32>,
}

/// Trait for Fable-guided reasoning engines
pub trait FableReasoningEngine {
    /// Predict the next tactic given a goal and context
    fn predict_tactic(
        &self,
        goal: ExprId,
        context: &ReasoningContext,
        budget: u32,
    ) -> Result<Vec<FableReasoningResult>, CoreError>;

    /// Select premises from candidates using Fable
    fn select_premises(
        &self,
        goal: ExprId,
        candidates: &[ExprId],
        k: usize,
        context: &ReasoningContext,
    ) -> Result<Vec<ExprId>, CoreError>;

    /// Perform guided search with Fable
    fn guided_search(
        &self,
        goal: ExprId,
        max_depth: usize,
        budget: u32,
        context: &ReasoningContext,
    ) -> Result<Vec<String>, CoreError>;

    /// Translate natural language to Chronos command
    fn translate_natural_language(
        &self,
        text: &str,
        context: &ReasoningContext,
    ) -> Result<ParsedChronosCommand, CoreError>;
}

/// Parsed Chronos command from natural language
#[derive(Debug, Clone)]
pub struct ParsedChronosCommand {
    pub intent: String,
    pub command: String,
    pub confidence: f32,
    pub entities: Vec<(String, String)>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ExprBuilder, Interner};

    #[test]
    fn test_reasoning_context_creation() {
        let interner = Arc::new(Interner::new());
        let ctx = ReasoningContext::new(Arc::clone(&interner));
        assert_eq!(ctx.step_count(), 0);
        assert!(ctx.budget().is_none());
    }

    #[test]
    fn test_reasoning_context_with_budget() {
        let interner = Arc::new(Interner::new());
        let ctx = ReasoningContext::new(Arc::clone(&interner)).with_budget(100);
        assert_eq!(ctx.budget(), Some(100));
        assert!(!ctx.is_budget_exhausted());
    }

    #[test]
    fn test_add_step_and_hypothesis() {
        // Build expressions with a local interner first
        let mut local_interner = Interner::new();
        let x = crate::symbol::intern("x");
        let var_x = {
            let mut builder = ExprBuilder::new(&mut local_interner);
            builder.var(x)
        };
        let one = {
            let mut builder = ExprBuilder::new(&mut local_interner);
            builder.int(1)
        };
        let expr = {
            let mut builder = ExprBuilder::new(&mut local_interner);
            builder.add(&[var_x, one])
        };

        let interner = Arc::new(local_interner);
        let mut ctx = ReasoningContext::new(Arc::clone(&interner));

        let symbol = x; // SymbolId for "x"
        ctx.add_hypothesis(symbol, expr);
        assert_eq!(ctx.get_hypothesis(&symbol), Some(expr));

        let step = ProofStep {
            step_number: 1,
            tactic: "simplify".to_string(),
            description: "Simplified x + 1".to_string(),
            before: Some(expr),
            after: Some(expr),
            justification: "No change needed".to_string(),
            confidence: 1.0,
        };
        ctx.add_step(step);
        assert_eq!(ctx.step_count(), 1);
    }

    #[test]
    fn test_memoization() {
        // Build expressions with a local interner first
        let mut local_interner = Interner::new();
        let x = crate::symbol::intern("x");
        let var_x = {
            let mut builder = ExprBuilder::new(&mut local_interner);
            builder.var(x)
        };
        let one = {
            let mut builder = ExprBuilder::new(&mut local_interner);
            builder.int(1)
        };
        let input = {
            let mut builder = ExprBuilder::new(&mut local_interner);
            builder.add(&[var_x, one])
        };
        let output = input; // Same expression for this test

        let interner = Arc::new(local_interner);
        let mut ctx = ReasoningContext::with_cache_size(Arc::clone(&interner), 10);

        ctx.memoize(input, output);
        assert_eq!(ctx.get_cached(input), Some(output));
    }
}