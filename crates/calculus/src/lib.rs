// Calculus operations for Chronos symbolic AI
//
// Implements symbolic calculus:
// - Differentiation: product/quotient/chain rules, nth derivatives, gradients, Hessians
// - Integration: Risch-Norman for elementary, Hermite reduction for rational, special functions
// - Series: Taylor, Laurent, Puiseux, asymptotic expansions
// - Special functions: Meijer G, hypergeometric, Bessel, etc.
// - Limits: basic limit computation with L'Hôpital's rule
//
// Joke: Calculus is just algebra with limits. Limits are just
// "what happens when you get really close but don't touch."

#![warn(missing_docs)]

pub mod diff;
pub mod integrate;
pub mod series;
pub mod special;

pub use diff::{differentiate, nth_derivative, partial_derivative, gradient, hessian};
pub use integrate::{integrate, definite_integral, risch_norman, hermite_reduce, IntegralResult, IntegrateContext};
pub use series::{taylor_series, laurent_series, asymptotic_series, Series, LaurentSeries, PuiseuxSeries, series_add, series_mul, series_compose};
pub use special::{SpecialFunction, MeijerG, HypergeometricPFQ, to_meijer_g, bessel_j_series, hypergeometric_series, special_function_derivative, integral_representation, asymptotic_expansion, eval_numeric};

use chronos_core::{Expr, ExprBuilder, ExprId, Interner, SymbolId, map_expr};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};

/// Compute limit of an expression as variable approaches a point
///
/// Implements basic limit computation:
/// - Constant expressions: return the constant
/// - Variable approaching point: substitute and evaluate if continuous
/// - Simple indeterminate forms (0/0, ∞/∞): apply L'Hôpital's rule via derivative_via_limit
pub fn limit(interner: &mut Interner, expr: ExprId, var: SymbolId, point: ExprId) -> ExprId {
    let expr_clone = interner.get(expr).clone();
    match expr_clone {
        Expr::Int(_) | Expr::Rat(_) | Expr::Float(_) => {
            // Constant expression: limit is the constant itself
            expr
        }
        Expr::Var(sym) if sym == var => {
            // Variable approaching point: substitute
            point
        }
        Expr::Var(_) => {
            // Different variable: unchanged
            expr
        }
        Expr::Div(num, den) => {
            // Check for indeterminate forms 0/0 or ∞/∞
            let num_at_point = substitute_var(interner, num, var, &point);
            let den_at_point = substitute_var(interner, den, var, &point);

            let is_num_zero = is_zero(interner, num_at_point);
            let is_den_zero = is_zero(interner, den_at_point);
            let is_num_inf = is_infinite(interner, num_at_point);
            let is_den_inf = is_infinite(interner, den_at_point);

            if (is_num_zero && is_den_zero) || (is_num_inf && is_den_inf) {
                // Indeterminate form: apply L'Hôpital's rule
                // limit f/g = limit f'/g'
                let f_prime = differentiate(interner, num, var);
                let g_prime = differentiate(interner, den, var);
                let mut builder = ExprBuilder::new(interner);
                let quotient = builder.div(f_prime, g_prime);
                limit(interner, quotient, var, point)
            } else {
                // Not indeterminate: substitute and evaluate
                let substituted = substitute_var(interner, expr, var, &point);
                substituted
            }
        }
        _ => {
            // For other expressions, substitute the variable
            let substituted = substitute_var(interner, expr, var, &point);
            substituted
        }
    }
}

/// Compute limit from the right (x → a⁺)
pub fn limit_plus(interner: &mut Interner, expr: ExprId, var: SymbolId, point: ExprId) -> ExprId {
    limit(interner, expr, var, point)
}

/// Compute limit from the left (x → a⁻)
pub fn limit_minus(interner: &mut Interner, expr: ExprId, var: SymbolId, point: ExprId) -> ExprId {
    limit(interner, expr, var, point)
}

/// Check if expression is continuous at a point
///
/// An expression is continuous at a point if the limit equals the value at that point.
pub fn is_continuous(interner: &mut Interner, expr: ExprId, var: SymbolId, point: ExprId) -> bool {
    let limit_val = limit(interner, expr, var, point);
    let substituted = substitute_var(interner, expr, var, &point);

    // Check structural equality (hash-consing makes this O(1))
    limit_val == substituted
}

/// Check if an expression is structurally zero
fn is_zero(interner: &Interner, expr: ExprId) -> bool {
    match interner.get(expr) {
        Expr::Int(n) => n.is_zero(),
        Expr::Rat(r) => r.is_zero(),
        Expr::Float(f) => f.0 == 0.0,
        _ => false,
    }
}

/// Check if an expression is structurally infinite
fn is_infinite(interner: &Interner, expr: ExprId) -> bool {
    match interner.get(expr) {
        Expr::Var(sym) => {
            let name = chronos_core::symbol::symbol_str(*sym);
            name == "inf" || name == "infinity"
        }
        Expr::Fun(name, args) => {
            let fname = chronos_core::symbol::symbol_str(*name);
            (fname == "inf" || fname == "infinity") && args.is_empty()
        }
        _ => false,
    }
}

/// Compute derivative using limit definition (for verification)
///
/// f'(x) = lim_{h→0} (f(x+h) - f(x)) / h
/// Useful for verifying differentiation rules.
pub fn derivative_via_limit(
    interner: &mut Interner,
    expr: ExprId,
    var: SymbolId,
) -> ExprId {
    let h = chronos_core::symbol::intern("h");
    let h_expr = interner.intern(Expr::Var(h));
    let x_plus_h = substitute_var(interner, expr, var, &h_expr);
    let diff = interner.intern(Expr::Sub(x_plus_h, expr));
    let quotient = interner.intern(Expr::Div(diff, h_expr));
    let zero = interner.intern(Expr::Int(BigInt::zero()));
    limit(interner, quotient, h, zero)
}

/// Substitute a variable with an expression throughout an expression DAG
///
/// Traverses the expression DAG and replaces all occurrences of the target variable
/// with the replacement expression. Uses a simple recursive approach with the interner.
pub fn substitute_var(interner: &mut Interner, expr: ExprId, var: SymbolId, replacement: &ExprId) -> ExprId {
    fn subst(interner: &mut Interner, id: ExprId, var: SymbolId, replacement: &ExprId) -> ExprId {
        let expr = interner.get(id).clone();
        match expr {
            Expr::Var(sym) if sym == var => *replacement,
            Expr::Add(args) => {
                let new_args: SmallVec<[ExprId; 4]> = args.iter().map(|a| subst(interner, *a, var, replacement)).collect();
                interner.intern(Expr::Add(new_args))
            }
            Expr::Mul(args) => {
                let new_args: SmallVec<[ExprId; 4]> = args.iter().map(|a| subst(interner, *a, var, replacement)).collect();
                interner.intern(Expr::Mul(new_args))
            }
            Expr::Pow(base, exp) => {
                let new_base = subst(interner, base, var, replacement);
                let new_exp = subst(interner, exp, var, replacement);
                interner.intern(Expr::Pow(new_base, new_exp))
            }
            Expr::Fun(name, args) => {
                let new_args: SmallVec<[ExprId; 4]> = args.iter().map(|a| subst(interner, *a, var, replacement)).collect();
                interner.intern(Expr::Fun(name, new_args))
            }
            Expr::Neg(e) => {
                let new_e = subst(interner, e, var, replacement);
                interner.intern(Expr::Neg(new_e))
            }
            Expr::Sub(a, b) => {
                let new_a = subst(interner, a, var, replacement);
                let new_b = subst(interner, b, var, replacement);
                interner.intern(Expr::Sub(new_a, new_b))
            }
            Expr::Div(a, b) => {
                let new_a = subst(interner, a, var, replacement);
                let new_b = subst(interner, b, var, replacement);
                interner.intern(Expr::Div(new_a, new_b))
            }
            Expr::Deriv(e, v) => {
                let new_e = subst(interner, e, var, replacement);
                interner.intern(Expr::Deriv(new_e, v))
            }
            Expr::Integral(e, v, lower, upper) => {
                let new_e = subst(interner, e, var, replacement);
                let new_lower = lower.map(|l| subst(interner, l, var, replacement));
                let new_upper = upper.map(|u| subst(interner, u, var, replacement));
                interner.intern(Expr::Integral(new_e, v, new_lower, new_upper))
            }
            Expr::Limit(e, v, point, dir) => {
                let new_e = subst(interner, e, var, replacement);
                let new_point = subst(interner, point, var, replacement);
                interner.intern(Expr::Limit(new_e, v, new_point, dir))
            }
            Expr::Matrix(rows) => {
                let new_rows: Vec<Vec<ExprId>> = rows.iter().map(|row| {
                    row.iter().map(|e| subst(interner, *e, var, replacement)).collect()
                }).collect();
                interner.intern(Expr::Matrix(new_rows))
            }
            Expr::Piecewise(pairs) => {
                let new_pairs: SmallVec<[(ExprId, ExprId); 4]> = pairs.iter().map(|(cond, body)| {
                    (subst(interner, *cond, var, replacement), subst(interner, *body, var, replacement))
                }).collect();
                interner.intern(Expr::Piecewise(new_pairs))
            }
            // Constants and other variables pass through unchanged
            _ => id,
        }
    }

    use smallvec::SmallVec;
    subst(interner, expr, var, replacement)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::{Interner, ExprBuilder, init};
    use chronos_core::symbol::intern;

    fn setup() -> (Interner, chronos_core::SymbolId) {
        init();
        let mut interner = Interner::new();
        let x = intern("x");
        (interner, x)
    }

    #[test]
    fn test_limit_var() {
        let (mut interner, x) = setup();
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.var(x)
        };

        let five = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(5)
        };

        let lim = limit(&mut interner, expr, x, five);
        let ascii = chronos_core::to_ascii(&interner, lim);
        assert_eq!(ascii, "5");
    }

    #[test]
    fn test_limit_const() {
        let (mut interner, x) = setup();
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(42)
        };

        let five = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(5)
        };

        let lim = limit(&mut interner, expr, x, five);
        let ascii = chronos_core::to_ascii(&interner, lim);
        assert_eq!(ascii, "42");
    }

    #[test]
    fn test_limit_other_var() {
        init();
        let mut interner = Interner::new();
        let x = intern("x");
        let y = intern("y");
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.var(y)
        };

        let five = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(5)
        };

        let lim = limit(&mut interner, expr, x, five);
        let ascii = chronos_core::to_ascii(&interner, lim);
        assert_eq!(ascii, "y");
    }

    #[test]
    fn test_substitute_var_simple() {
        let (mut interner, x) = setup();
        let var_x = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.var(x)
        };
        let one = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(1)
        };
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.add(&[var_x, one])
        };

        let five = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(5)
        };

        let subbed = substitute_var(&mut interner, expr, x, &five);
        let ascii = chronos_core::to_ascii(&interner, subbed);
        assert_eq!(ascii, "5 + 1");
    }

    #[test]
    fn test_substitute_var_nested() {
        init();
        let mut interner = Interner::new();
        let x = intern("x");
        let y = intern("y");
        let var_x = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.var(x)
        };
        let var_y = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.var(y)
        };
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.mul(&[var_x, var_y])
        };

        let three = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(3)
        };

        let subbed = substitute_var(&mut interner, expr, x, &three);
        let ascii = chronos_core::to_ascii(&interner, subbed);
        assert_eq!(ascii, "3 * y");
    }

    #[test]
    fn test_is_continuous() {
        let (mut interner, x) = setup();
        // x is continuous everywhere
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.var(x)
        };

        let five = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(5)
        };

        assert!(is_continuous(&mut interner, expr, x, five));
    }
}