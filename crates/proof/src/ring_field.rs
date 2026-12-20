// Ring and field normalization tactics via e-graph

use super::kernel::{Kernel, Proof, Theorem};
use super::linarith::extract_vars_from_exprs;
use chronos_core::{Expr, ExprBuilder, ExprId, Interner, SymbolId};
#[cfg(feature = "simplify")]
use chronos_simplify::{Simplifier, SimplifyConfig};
use chronos_polynomial::{expr_to_poly, groebner_basis, Coeff, Polynomial, TermOrder};
use egg::{EGraph, Runner, Extractor};
use std::sync::Arc;

#[cfg(feature = "simplify")]
/// Ring normalization tactic
pub struct RingNormalizer {
    simplifier: Simplifier,
}

#[cfg(feature = "simplify")]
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

#[cfg(feature = "simplify")]
/// Field normalization tactic
pub struct FieldNormalizer {
    simplifier: Simplifier,
}

#[cfg(feature = "simplify")]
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

/// Ring tactic: prove an equality goal by polynomial identity.
///
/// The decision procedure is polynomial normalization (`expr_to_poly`:
/// both sides must have the same sparse normal form). `Proof::Simp` is
/// the kernel's trusted-oracle proof for that computation. Works with
/// or without the `simplify` feature.
pub fn ring_tactic(
    interner: &mut Interner,
    goal: ExprId,
) -> Result<Proof, String> {
    let e = interner.get(goal).clone();
    match e {
        Expr::Fun(sym, args) if args.len() == 2 && chronos_core::symbol::symbol_str(sym) == "=" => {
            let (a, b) = (args[0], args[1]);
            match poly_eq(interner, a, b) {
                Ok(true) => Ok(Proof::Simp(goal)),
                Ok(false) => Err("ring: expressions not equal".to_string()),
                Err(e) => Err(e),
            }
        }
        _ => Err("ring tactic: goal must be an equality".to_string()),
    }
}

/// Combined ring/field tactic for use in proof scripts
#[cfg(feature = "simplify")]
pub fn field_tactic(
    interner: &mut Interner,
    goal: ExprId,
) -> Result<Proof, String> {
    let e = interner.get(goal);
    match e {
        Expr::Fun(sym, args) if args.len() == 2 => {
            let fname = chronos_core::symbol::symbol_str(*sym);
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

#[cfg(not(feature = "simplify"))]
pub fn field_tactic(
    interner: &mut Interner,
    goal: ExprId,
) -> Result<Proof, String> {
    // Without the simplifier we can still close polynomial identities
    // (including division by nonzero constants) via expr_to_poly.
    ring_tactic(interner, goal)
}

/// Polynomial equality via e-graph
pub fn poly_eq(
    interner: &mut Interner,
    a: ExprId,
    b: ExprId,
) -> Result<bool, String> {
    // Convert to polynomials and check equality
    let vars = extract_vars_from_exprs(interner, &[a, b]);

    let poly_a = expr_to_poly(interner, a, &vars);
    let poly_b = expr_to_poly(interner, b, &vars);

    match (poly_a, poly_b) {
        (Some(pa), Some(pb)) => {
            // Coeff arithmetic has no Float x Int arm, so when either side
            // uses Float coefficients, convert both sides to Float first.
            fn floatify(p: &Polynomial) -> Option<Polynomial> {
                use num_traits::ToPrimitive;
                let mut out = Polynomial::new(p.variables.clone());
                for (m, c) in &p.terms {
                    let fc = match c {
                        Coeff::Float(f) => Coeff::Float(*f),
                        Coeff::Int(i) => Coeff::Float(i.to_f64()?),
                        Coeff::Rat(r) => Coeff::Float(r.to_f64()?),
                        Coeff::Expr(e) => Coeff::Expr(*e),
                    };
                    out.terms.insert(m.clone(), fc);
                }
                Some(out)
            }
            let has_float = |p: &Polynomial| {
                p.terms.values().any(|c| matches!(c, Coeff::Float(_)))
            };
            let (pa, pb) = if has_float(&pa) || has_float(&pb) {
                match (floatify(&pa), floatify(&pb)) {
                    (Some(a), Some(b)) => (a, b),
                    _ => return Err("Could not convert to polynomial".to_string()),
                }
            } else {
                (pa, pb)
            };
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
    use chronos_core::Interner;

    #[test]
    fn test_ring_normalizer() {
        let interner = Arc::new(Interner::new());
        #[cfg(feature = "simplify")]
        let mut normalizer = RingNormalizer::new(interner);
        // Would test normalization
    }
}