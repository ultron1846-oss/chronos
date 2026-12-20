// E-graph based simplification engine for Chronos symbolic AI
//
// Uses the egg library for equality saturation (e-graphs).
// Applies rewrite rules until saturation, then extracts the simplest form.
// Supports ring/field axioms, trig, log, exp, calculus, and special functions.
//
// Joke: E-graphs are like spreadsheets for expressions — every cell knows
// all its equivalent forms. The extractor just picks the prettiest one.

#![warn(missing_docs)]

pub mod analysis;
pub mod extract;
pub mod rules;

use crate::analysis::{ComplexityAnalysis, PolynomialAnalysis, SizeAnalysis};
use crate::rules::all_rules;
use egg::{EGraph, Extractor, Runner};
use chronos_core::{Expr, ExprBuilder, ExprId, Interner, SymbolId};
use std::sync::Arc;
use thiserror::Error;

/// Simplification errors
#[derive(Debug, Error)]
pub enum SimplifyError {
    #[error("E-graph saturation failed: {0}")]
    Saturation(String),
    #[error("Extraction failed: {0}")]
    Extraction(String),
    #[error("Invalid expression: {0}")]
    InvalidExpression(String),
}

/// Result type for simplification
pub type SimplifyResult<T> = Result<T, SimplifyError>;

/// Configuration for the simplifier
#[derive(Debug, Clone)]
pub struct SimplifyConfig {
    /// Maximum number of e-graph iterations (saturation rounds)
    pub max_iterations: usize,
    /// Maximum e-graph size (nodes) before stopping
    pub max_nodes: usize,
    /// Time limit in milliseconds
    pub time_limit_ms: Option<u64>,
    /// Enable specific rule sets
    pub enable_ring: bool,
    pub enable_field: bool,
    pub enable_trig: bool,
    pub enable_log: bool,
    pub enable_exp: bool,
    pub enable_calculus: bool,
    pub enable_special: bool,
    /// Extraction strategy
    pub extract_strategy: ExtractStrategy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtractStrategy {
    /// Extract smallest expression (by node count)
    Smallest,
    /// Extract expression with lowest complexity
    LowestComplexity,
    /// Extract with custom cost function
    Custom,
}

impl Default for SimplifyConfig {
    fn default() -> Self {
        Self {
            max_iterations: 1000,
            max_nodes: 100000,
            time_limit_ms: Some(5000),
            enable_ring: true,
            enable_field: true,
            enable_trig: true,
            enable_log: true,
            enable_exp: true,
            enable_calculus: false,
            enable_special: false,
            extract_strategy: ExtractStrategy::Smallest,
        }
    }
}

/// Main simplifier struct
///
/// Wraps an e-graph and applies rewrite rules to find equivalent expressions.
/// The best (simplest) equivalent is extracted at the end.
pub struct Simplifier {
    config: SimplifyConfig,
    interner: Arc<Interner>,
}

impl Simplifier {
    /// Create a new simplifier with default config
    pub fn new(interner: Arc<Interner>) -> Self {
        Self {
            config: SimplifyConfig::default(),
            interner,
        }
    }

    /// Create a new simplifier with custom config
    pub fn with_config(interner: Arc<Interner>, config: SimplifyConfig) -> Self {
        Self { config, interner }
    }

    /// Simplify an expression using equality saturation
    ///
    /// 1. Build e-graph from input expression
    /// 2. Run rewrite rules until saturation or limits hit
    /// 3. Extract simplest equivalent expression
    pub fn simplify(&mut self, expr: ExprId) -> SimplifyResult<ExprId> {
        // Build e-graph with the expression
        let mut egraph: EGraph<Expr, ()> = EGraph::default();
        let expr_id = egraph.add(expr.clone());

        // Select rules based on config
        let mut rules = Vec::new();
        if self.config.enable_ring {
            rules.extend(self::rules::ring::ring_rules());
        }
        if self.config.enable_field {
            rules.extend(self::rules::ring::field_rules());
        }
        if self.config.enable_trig {
            rules.extend(self::rules::trig::trig_rules());
        }
        if self.config.enable_log {
            rules.extend(self::rules::log::log_rules());
        }
        if self.config.enable_exp {
            rules.extend(self::rules::exp::exp_rules());
        }
        if self.config.enable_calculus {
            rules.extend(self::rules::calculus::calculus_rules());
        }
        if self.config.enable_special {
            rules.extend(self::rules::special::special_rules());
        }

        // Run saturation
        let runner = Runner::default()
            .with_egraph(egraph)
            .with_iter_limit(self.config.max_iterations)
            .with_node_limit(self.config.max_nodes)
            .run(&rules);

        // Extract simplified expression
        let extractor = Extractor::new(&runner.egraph, self::extract::SizeExtractor);
        let (_, best) = extractor
            .find_best(runner.egraph.roots()[0])
            .map_err(|e| SimplifyError::Extraction(e.to_string()))?;

        // Convert back to ExprId in our interner
        let mut builder = ExprBuilder::new(Arc::get_mut(&mut self.interner).unwrap());
        let result = self::extract::extract_expr(&runner.egraph, &best, &mut builder)?;

        Ok(result)
    }

    /// Simplify with a specific rule set
    pub fn simplify_with_rules(&mut self, expr: ExprId, rules: &[egg::Rewrite<Expr, ()>]) -> SimplifyResult<ExprId> {
        let mut egraph: EGraph<Expr, ()> = EGraph::default();
        let _expr_id = egraph.add(expr.clone());

        let runner = Runner::default()
            .with_egraph(egraph)
            .with_iter_limit(self.config.max_iterations)
            .with_node_limit(self.config.max_nodes)
            .run(rules);

        let extractor = Extractor::new(&runner.egraph, self::extract::SizeExtractor);
        let (_, best) = extractor
            .find_best(runner.egraph.roots()[0])
            .map_err(|e| SimplifyError::Extraction(e.to_string()))?;

        let mut builder = ExprBuilder::new(Arc::get_mut(&mut self.interner).unwrap());
        let result = self::extract::extract_expr(&runner.egraph, &best, &mut builder)?;

        Ok(result)
    }

    /// Get the current config
    pub fn config(&self) -> &SimplifyConfig {
        &self.config
    }

    /// Update config
    pub fn set_config(&mut self, config: SimplifyConfig) {
        self.config = config;
    }
}

/// Convenience function for simple simplification
pub fn simplify(interner: &mut Interner, expr: ExprId) -> SimplifyResult<ExprId> {
    let mut simplifier = Simplifier::new(Arc::new(interner.clone()));
    simplifier.simplify(expr)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::{Interner, ExprBuilder};
    use chronos_core::symbol::intern;

    #[test]
    fn test_simplify_add_zero() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let x = intern("x");
        let expr = builder.add(&[builder.var(x), builder.int(0)]);

        let mut simplifier = Simplifier::new(Arc::new(interner));
        let simplified = simplifier.simplify(expr).unwrap();

        let ascii = chronos_core::to_ascii(simplifier.interner.as_ref(), simplified);
        assert_eq!(ascii, "x");
    }

    #[test]
    fn test_simplify_mul_one() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let x = intern("x");
        let expr = builder.mul(&[builder.var(x), builder.int(1)]);

        let mut simplifier = Simplifier::new(Arc::new(interner));
        let simplified = simplifier.simplify(expr).unwrap();

        let ascii = chronos_core::to_ascii(simplifier.interner.as_ref(), simplified);
        assert_eq!(ascii, "x");
    }

    #[test]
    fn test_simplify_mul_zero() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let x = intern("x");
        let expr = builder.mul(&[builder.var(x), builder.int(0)]);

        let mut simplifier = Simplifier::new(Arc::new(interner));
        let simplified = simplifier.simplify(expr).unwrap();

        let ascii = chronos_core::to_ascii(simplifier.interner.as_ref(), simplified);
        assert_eq!(ascii, "0");
    }

    #[test]
    fn test_simplify_neg_neg() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let x = intern("x");
        let expr = builder.neg(builder.neg(builder.var(x)));

        let mut simplifier = Simplifier::new(Arc::new(interner));
        let simplified = simplifier.simplify(expr).unwrap();

        let ascii = chronos_core::to_ascii(simplifier.interner.as_ref(), simplified);
        assert_eq!(ascii, "x");
    }
}