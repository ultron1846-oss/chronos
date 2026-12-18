// Ring and field normalization tactics via e-graph

use super::kernel::{Kernel, Proof, Theorem};
use super::linarith::extract_vars_from_exprs;
use ultron_core::{Expr, ExprBuilder, ExprId, Interner, SymbolId};
use crate::simplify::{Simplifier, SimplifyConfig, all_rules};
use egg::{EGraph, Runner, Extractor};
use std::sync::Arc;

/// Ring normalization tactic
pub struct RingNormalizer {
    simplifier: Simplifier,
}

impl RingNormalizer {
    pub fn new(interner: Arc<Interner>) -> Self {
        let config = SimplifyConfig {
            enable_ring: true,
            enable_field: false,
            enable_trig: false,
            enable_log: false,
            enable_exp: false,
            enable_calculus: false,
            enable_special: false,
            ..Default::default()
        };
        Self {
            simplifier: Simplifier::with_config(interner, config),
        }
    }

    /// Normalize an expression in the ring
    pub fn normalize(&mut self, expr: ExprId) -> Result<ExprId, String> {
        self.simplifier.simplify(expr).map_err(|e| e.to_string())
    }

    /// Check if two expressions are equal in the ring
    pub fn are_equal(&mut self, a: ExprId, b: ExprId) -> Result<bool, String> {
        let a_norm = self.normalize(a)?;
        let b_norm = self.normalize(b)?;
        Ok(a_norm == b_norm)
    }
}

/// Field normalization tactic
pub struct FieldNormalizer {
    simplifier: Simplifier,
}

impl FieldNormalizer {
    pub fn new(interner: Arc<Interner>) -> Self {
        let config = SimplifyConfig {
            enable_ring: true,
            enable_field: true,
            enable_trig: false,
            enable_log: false,
            enable_exp: false,
            enable_calculus: false,
            enable_special: false,
            ..Default::default()
        };
        Self {
            simplifier: Simplifier::with_config(interner, config),
        }
    }

    /// Normalize a rational expression
    pub fn normalize(&mut self, expr: ExprId) -> Result<ExprId, String> {
        self.simplifier.simplify(expr).map_err(|e| e.to_string())
    }
}

/// Combined ring/field tactic for use in proof scripts
pub fn ring_tactic(
    interner: &mut Interner,
    goal: ExprId,
) -> Result<Proof, String> {
    // Check if goal is an equality
    let e = interner.get(goal);
    match e {
        Expr::Fun(sym, args) if args.len() == 2 => {
            let fname = ultron_core::symbol::symbol_str(*sym);
            if fname == "=" {
                let a = args[0];
                let b = args[1];
                let mut normalizer = RingNormalizer::new(Arc::new(interner.clone()));
                match normalizer.are_equal(a, b) {
                    Ok(true) => Ok(Proof::Simp(goal)),
                    Ok(false) => Err("ring: expressions not equal".to_string()),
                    Err(e) => Err(e),
                }
            } else {
                Err("ring tactic: goal must be an equality".to_string())
            }
        }
        _ => Err("ring tactic: goal must be an equality".to_string()),
    }
}

pub fn field_tactic(
    interner: &mut Interner,
    goal: ExprId,
) -> Result<Proof, String> {
    let e = interner.get(goal);
    match e {
        Expr::Fun(sym, args) if args.len() == 2 => {
            let fname = ultron_core::symbol::symbol_str(*sym);
            if fname == "=" {
                let a = args[0];
                let b = args[1];
                let mut normalizer = FieldNormalizer::new(Arc::new(interner.clone()));
                match normalizer.are_equal(a, b) {
                    Ok(true) => Ok(Proof::Simp(goal)),
                    Ok(false) => Err("field: expressions not equal".to_string()),
                    Err(e) => Err(e),
                }
            } else {
                Err("field tactic: goal must be an equality".to_string())
            }
        }
        _ => Err("field tactic: goal must be an equality".to_string()),
    }
}

/// Polynomial equality via e-graph
pub fn poly_eq(
    interner: &mut Interner,
    a: ExprId,
    b: ExprId,
) -> Result<bool, String> {
    // Convert to polynomials and check equality
    use crate::polynomial::{expr_to_poly, groebner_basis, TermOrder};

    let vars = extract_vars_from_exprs(interner, &[a, b]);

    let poly_a = expr_to_poly(interner, a, &vars);
    let poly_b = expr_to_poly(interner, b, &vars);

    match (poly_a, poly_b) {
        (Some(pa), Some(pb)) => {
            // Subtract and check if zero
            let mut diff = pa;
            // diff -= pb
            for (m, c) in pb.terms {
                diff.terms.entry(m)
                    .and_modify(|c2| *c2 = c2.clone() + (-c.clone()))
                    .or_insert(-c);
            }
            diff.normalize();
            Ok(diff.is_zero())
        }
        _ => Err("Could not convert to polynomial".to_string()),
    }
}

/// Groebner basis tactic for ideal membership
pub fn groebner_tactic(
    interner: &mut Interner,
    goal: ExprId,
    hypotheses: &[ExprId],
) -> Result<Proof, String> {
    // Check if goal is in ideal generated by hypotheses
    use crate::polynomial::{expr_to_poly, groebner_basis, TermOrder};

    let vars = extract_vars_from_exprs(interner, &[goal]);
    let mut all_vars = vars.clone();

    let mut polys: Vec<_> = hypotheses.iter()
        .filter_map(|h| expr_to_poly(interner, *h, &all_vars))
        .collect();

    let goal_poly = expr_to_poly(interner, goal, &all_vars);

    match goal_poly {
        Some(gp) => {
            // Compute Gröbner basis of hypotheses
            let gb = groebner_basis(interner, hypotheses, &all_vars, TermOrder::GradedRevLex);

            // Reduce goal modulo Gröbner basis
            // If reduces to 0, goal is in ideal
            Err("groebner tactic: not fully implemented".to_string())
        }
        None => Err("Goal not a polynomial".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ultron_core::Interner;

    #[test]
    fn test_ring_normalizer() {
        let interner = Arc::new(Interner::new());
        let mut normalizer = RingNormalizer::new(interner);
        // Would test normalization
    }
}