// E-graph based simplification engine for Chronos symbolic AI
//
// Uses the egg library for equality saturation (e-graphs) over the
// binary `MathLang` adaptor (see `lang.rs`). Constant folding is done
// by a real egg analysis (`analysis.rs`) that tracks exact rational
// values per e-class and materializes folded constants; extraction
// picks the smallest equivalent term (`extract.rs`).
//
// The public surface (`Simplifier`, `SimplifyConfig`,
// `SimplifyError`, free `simplify`) is unchanged from the original
// design; internals now compile against egg 0.11.

#![warn(missing_docs)]

/// Constant-folding analysis + rewrite conditions.
pub mod analysis;
/// Smallest-term extraction from a saturated e-graph.
pub mod extract;
/// The egg language adaptor and `Expr` conversions.
pub mod lang;
/// Rewrite rule sets.
pub mod rules;

use crate::analysis::ConstantFoldAnalysis;
use crate::lang::MathLang;
use egg::{Rewrite, Runner};
use chronos_core::{ExprId, Interner};
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;

/// A rewrite rule over the simplifier's language/analysis pair.
pub type MathRewrite = Rewrite<MathLang, ConstantFoldAnalysis>;

/// Simplification errors
#[derive(Debug, Error)]
pub enum SimplifyError {
    #[error("E-graph saturation failed: {0}")]
    /// Saturation failed.
    Saturation(String),
    #[error("Extraction failed: {0}")]
    /// Extraction failed.
    Extraction(String),
    #[error("Invalid expression: {0}")]
    /// The input expression was invalid.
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
    /// Enable field rules (requires ring rules too)
    pub enable_field: bool,
    /// Enable trigonometric rules
    pub enable_trig: bool,
    /// Enable logarithmic rules
    pub enable_log: bool,
    /// Enable exponential rules
    pub enable_exp: bool,
    /// Enable calculus rules (derivatives/integrals)
    pub enable_calculus: bool,
    /// Enable special-function rules
    pub enable_special: bool,
    /// Extraction strategy
    pub extract_strategy: ExtractStrategy,
}

/// Extraction strategy (all currently extracted by node count; the
/// enum is kept for API compatibility).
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
/// Wraps an e-graph and applies rewrite rules to find equivalent
/// expressions. The best (simplest) equivalent is extracted at the
/// end, and converted back into the simplifier's interner.
///
/// Note on interner ownership: results are interned into the
/// simplifier's own `Arc<Interner>`. If that `Arc` is shared, it is
/// replaced by a deep clone (expression IDs are preserved) so the
/// new nodes have somewhere to live; read the result via
/// `simplifier.interner` (as existing callers do).
pub struct Simplifier {
    /// Current configuration.
    pub config: SimplifyConfig,
    /// The interner input/output expressions live in.
    pub interner: Arc<Interner>,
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

    /// The rule set selected by the current config.
    fn selected_rules(&self) -> Vec<MathRewrite> {
        let mut rules = Vec::new();
        if self.config.enable_field {
            rules.extend(rules::field_rules());
        } else if self.config.enable_ring {
            rules.extend(rules::ring_rules());
        }
        if self.config.enable_ring || self.config.enable_field {
            rules.extend(rules::constant_rules());
        }
        if self.config.enable_trig {
            rules.extend(rules::trig_rules());
        }
        if self.config.enable_log {
            rules.extend(rules::log_rules());
        }
        if self.config.enable_exp {
            rules.extend(rules::exp_rules());
        }
        if self.config.enable_calculus {
            rules.extend(rules::calculus_rules());
        }
        if self.config.enable_special {
            rules.extend(rules::special_rules());
        }
        rules
    }

    fn run_saturation(
        &mut self,
        expr: ExprId,
        rules: &[MathRewrite],
    ) -> SimplifyResult<ExprId> {
        // 1. Convert to the e-graph language and saturate.
        let rexpr = lang::expr_to_recexpr(&self.interner, expr);
        let mut runner = Runner::<MathLang, ConstantFoldAnalysis>::default()
            .with_expr(&rexpr)
            .with_iter_limit(self.config.max_iterations.max(1))
            .with_node_limit(self.config.max_nodes.max(1));
        if let Some(ms) = self.config.time_limit_ms {
            runner = runner.with_time_limit(Duration::from_millis(ms));
        }
        let runner = runner.run(rules);
        let root = runner.roots.first().copied().ok_or_else(|| {
            SimplifyError::Saturation("runner produced no root".to_string())
        })?;

        // 2. Extract the smallest equivalent form.
        let best = extract::extract_best(&runner.egraph, root);

        // 3. Convert back, interning into our interner. If the Arc is
        // shared (callers may hold clones), swap in a deep clone so
        // `Arc::get_mut` succeeds; deep clones preserve all IDs.
        if Arc::get_mut(&mut self.interner).is_none() {
            self.interner = Arc::new((*self.interner).clone());
        }
        let interner = Arc::get_mut(&mut self.interner)
            .expect("interner Arc is uniquely owned after clone check");
        lang::recexpr_to_expr(&best, interner)
    }

    /// Simplify an expression using equality saturation
    pub fn simplify(&mut self, expr: ExprId) -> SimplifyResult<ExprId> {
        let rules = self.selected_rules();
        self.run_saturation(expr, &rules)
    }

    /// Simplify with a specific rule set
    pub fn simplify_with_rules(
        &mut self,
        expr: ExprId,
        rules: &[MathRewrite],
    ) -> SimplifyResult<ExprId> {
        self.run_saturation(expr, rules)
    }

    /// Get the current config
    pub fn config(&self) -> &SimplifyConfig {
        &self.config
    }

    /// Update config
    pub fn set_config(&mut self, config: SimplifyConfig) {
        self.config = config;
    }

    /// The interner expressions live in.
    pub fn interner(&self) -> &Interner {
        &self.interner
    }
}

/// Convenience function for simple simplification.
///
/// Simplifies in a clone of `interner` (the simplifier needs owned
/// interning capacity), then rebuilds the result expression into the
/// caller's interner so the returned `ExprId` is valid there.
pub fn simplify(interner: &mut Interner, expr: ExprId) -> SimplifyResult<ExprId> {
    let mut simplifier = Simplifier::new(Arc::new(interner.clone()));
    let simplified = simplifier.simplify(expr)?;
    let rexpr = lang::expr_to_recexpr(&simplifier.interner, simplified);
    lang::recexpr_to_expr(&rexpr, interner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::ExprBuilder;
    use chronos_core::symbol::intern;
    use chronos_core::Interner;

    #[test]
    fn test_simplify_add_zero() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let x = intern("x");
        let expr = { let __chronos_t1 = &[builder.var(x), builder.int(0)]; builder.add(__chronos_t1) };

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
        let expr = { let __chronos_t2 = &[builder.var(x), builder.int(1)]; builder.mul(__chronos_t2) };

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
        let expr = { let __chronos_t3 = &[builder.var(x), builder.int(0)]; builder.mul(__chronos_t3) };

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
        let expr = { let __chronos_t5 = { let __chronos_t4 = builder.var(x); builder.neg(__chronos_t4) }; builder.neg(__chronos_t5) };

        let mut simplifier = Simplifier::new(Arc::new(interner));
        let simplified = simplifier.simplify(expr).unwrap();

        let ascii = chronos_core::to_ascii(simplifier.interner.as_ref(), simplified);
        assert_eq!(ascii, "x");
    }

    #[test]
    fn test_simplify_constant_folding() {
        // Exercises the analysis-driven folding (the old stub
        // conditions never fired): 2 + 3 * 4 - 1 -> 13.
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);
        let expr = { let __chronos_t8 = { let __chronos_t7 = &[builder.int(2), { let __chronos_t6 = &[builder.int(3), builder.int(4)]; builder.mul(__chronos_t6) }]; builder.add(__chronos_t7) }; let __chronos_t9 = builder.int(1); builder.sub(__chronos_t8, __chronos_t9, ) };

        let mut simplifier = Simplifier::new(Arc::new(interner));
        let simplified = simplifier.simplify(expr).unwrap();

        let ascii = chronos_core::to_ascii(simplifier.interner.as_ref(), simplified);
        assert_eq!(ascii, "13");
    }

    #[test]
    fn test_simplify_free_function() {
        // The free function rebuilds the result into the caller's
        // interner.
        let mut interner = Interner::new();
        let x = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.var(intern("x"))
        };
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            { let __chronos_t10 = &[x, builder.int(0)]; builder.add(__chronos_t10) }
        };
        let simplified = super::simplify(&mut interner, expr).unwrap();
        assert_eq!(chronos_core::to_ascii(&interner, simplified), "x");
    }
}
