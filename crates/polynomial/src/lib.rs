// Polynomial arithmetic and Gröbner bases for Chronos symbolic AI
//
// Implements multivariate polynomial arithmetic, factorization, and
// Gröbner basis computation (F4 algorithm). Used for solving polynomial
// systems, ideal membership, and algebraic geometry.
//
// Joke: Gröbner bases are like a Swiss Army knife for polynomials —
// they solve everything, but you need a PhD to use them properly.

#![warn(missing_docs)]

pub mod arithmetic;
pub mod factorization;
pub mod groebner;

pub use arithmetic::{Monomial, Polynomial, Coeff, gcd, resultant, square_free_factor};
pub use factorization::{hensel_lift, berlekamp_factor, cantor_zassenhaus};
pub use groebner::{F4Algorithm, TermOrder, modular_groebner, rational_reconstruction};

use chronos_core::{Expr, ExprBuilder, ExprId, Interner, SymbolId};

/// Convert expression to polynomial (if possible)
///
/// Attempts to view an expression as a polynomial in the given variables.
/// Returns None if the expression isn't polynomial (e.g., has sin, exp, etc.).
pub fn expr_to_poly(interner: &Interner, expr: ExprId, vars: &[SymbolId]) -> Option<Polynomial> {
    use num_bigint::BigInt;
    use num_rational::BigRational;
    use num_traits::{One, ToPrimitive, Zero};

    let n = vars.len();
    let const_poly = |c: Coeff| {
        Polynomial::from_term(Monomial::new(vec![0; n]), c, vars.to_vec())
    };

    // Coeff arithmetic has no Float x Int arm, so whenever a Float
    // coefficient is involved both operands are converted to Float first.
    fn has_float(p: &Polynomial) -> bool {
        p.terms.values().any(|c| matches!(c, Coeff::Float(_)))
    }
    fn floatify(p: &Polynomial) -> Option<Polynomial> {
        let mut out = Polynomial::new(p.variables.clone());
        for (m, c) in &p.terms {
            let fc = match c {
                Coeff::Float(f) => Coeff::Float(*f),
                Coeff::Int(i) => Coeff::Float(i.to_f64()?),
                Coeff::Rat(r) => Coeff::Float(r.to_f64()?),
                Coeff::Expr(_) => return None,
            };
            out.terms.insert(m.clone(), fc);
        }
        Some(out)
    }
    fn neg_poly(p: &Polynomial) -> Polynomial {
        let mut out = Polynomial::new(p.variables.clone());
        for (m, c) in &p.terms {
            out.terms.insert(m.clone(), -c.clone());
        }
        out.normalize();
        out
    }
    fn mul_polys(a: &Polynomial, b: &Polynomial) -> Option<Polynomial> {
        if has_float(a) || has_float(b) {
            Some(floatify(a)?.mul(&floatify(b)?))
        } else {
            Some(a.mul(b))
        }
    }

    match interner.get(expr) {
        Expr::Int(v) => Some(const_poly(Coeff::Int(v.clone()))),
        Expr::Rat(r) => Some(const_poly(Coeff::Rat(r.clone()))),
        Expr::Float(f) => Some(const_poly(Coeff::Float(f.0))),
        Expr::Var(sym) => {
            let idx = vars.iter().position(|v| *v == *sym)?;
            let mut exps = vec![0; n];
            exps[idx] = 1;
            Some(Polynomial::from_term(
                Monomial::new(exps),
                Coeff::one(),
                vars.to_vec(),
            ))
        }
        Expr::Add(args) => {
            let mut acc = Polynomial::zero(vars.to_vec());
            for arg in args {
                let p = expr_to_poly(interner, *arg, vars)?;
                if has_float(&acc) || has_float(&p) {
                    acc = floatify(&acc)?;
                    let p = floatify(&p)?;
                    acc.add(&p);
                } else {
                    acc.add(&p);
                }
            }
            Some(acc)
        }
        Expr::Mul(args) => {
            let mut acc = const_poly(Coeff::one());
            for arg in args {
                let p = expr_to_poly(interner, *arg, vars)?;
                acc = mul_polys(&acc, &p)?;
            }
            Some(acc)
        }
        Expr::Neg(e) => {
            let p = expr_to_poly(interner, *e, vars)?;
            Some(neg_poly(&p))
        }
        Expr::Sub(a, b) => {
            let pa = expr_to_poly(interner, *a, vars)?;
            let pb = expr_to_poly(interner, *b, vars)?;
            let (pa, pb) = if has_float(&pa) || has_float(&pb) {
                (floatify(&pa)?, floatify(&pb)?)
            } else {
                (pa, pb)
            };
            let mut acc = pa;
            acc.add(&neg_poly(&pb));
            Some(acc)
        }
        Expr::Pow(base, exp) => {
            let exp_u = match interner.get(*exp) {
                Expr::Int(v) if *v >= BigInt::zero() => v.to_u32()?,
                _ => return None,
            };
            if exp_u > 1024 {
                return None;
            }
            let bp = expr_to_poly(interner, *base, vars)?;
            let mut acc = const_poly(Coeff::one());
            let mut cur = bp;
            let mut e = exp_u;
            while e > 0 {
                if e & 1 == 1 {
                    acc = mul_polys(&acc, &cur)?;
                }
                e >>= 1;
                if e > 0 {
                    cur = mul_polys(&cur, &cur)?;
                }
            }
            Some(acc)
        }
        Expr::Div(a, b) => {
            let pa = expr_to_poly(interner, *a, vars)?;
            let pb = expr_to_poly(interner, *b, vars)?;
            // Only division by a nonzero constant stays polynomial.
            if pb.terms.len() != 1 {
                return None;
            }
            let (mono, coeff) = pb.terms.iter().next()?;
            if !mono.exponents.iter().all(|&e| e == 0) {
                return None;
            }
            let recip = match coeff {
                Coeff::Int(i) if !i.is_zero() => {
                    Coeff::Rat(BigRational::new(BigInt::one(), i.clone()))
                }
                Coeff::Rat(r) if !r.is_zero() => Coeff::Rat(r.recip()),
                Coeff::Float(f) if *f != 0.0 => Coeff::Float(1.0 / *f),
                _ => return None,
            };
            let mut acc = pa;
            let recip = if has_float(&acc) && !matches!(recip, Coeff::Float(_)) {
                acc = floatify(&acc)?;
                match recip {
                    Coeff::Int(i) => Coeff::Float(i.to_f64()?),
                    Coeff::Rat(r) => Coeff::Float(r.to_f64()?),
                    other => other,
                }
            } else {
                recip
            };
            acc.mul_scalar(recip);
            acc.normalize();
            Some(acc)
        }
        _ => None,
    }
}

/// Convert polynomial to expression
pub fn poly_to_expr(poly: &Polynomial, interner: &mut Interner) -> ExprId {
    poly.to_expr(interner)
}

/// Compute Gröbner basis for a set of expressions
///
/// Converts expressions to polynomials, runs F4 algorithm, converts back.
/// The term order affects both performance and the resulting basis.
pub fn groebner_basis(
    interner: &mut Interner,
    exprs: &[ExprId],
    vars: &[SymbolId],
    order: TermOrder,
) -> Vec<ExprId> {
    let mut polys: Vec<Polynomial> = exprs.iter()
        .filter_map(|e| expr_to_poly(interner, *e, vars))
        .collect();

    let algo = F4Algorithm::new(order);
    let gb = algo.groebner(&mut polys);

    gb.iter().map(|p| poly_to_expr(p, interner)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;
    use num_bigint::BigInt;

    #[test]
    fn test_poly_basic() {
        let interner = Interner::new();
        let x = chronos_core::symbol::intern("x");

        let mut p = Polynomial::new(vec![x]);
        p.terms.insert(Monomial::new(vec![1]), Coeff::Int(BigInt::from(2)));

        assert_eq!(p.degree(), 1);
    }
}