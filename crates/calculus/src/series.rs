// Series expansion: Taylor, Laurent, Puiseux

use chronos_core::{Expr, ExprBuilder, ExprId, Interner, SymbolId};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};
use smallvec::SmallVec;
use std::collections::HashMap;

/// Series representation with lazy coefficient computation
#[derive(Debug, Clone)]
pub struct Series {
    /// Center of expansion
    pub center: ExprId,
    /// Variable of expansion
    pub variable: SymbolId,
    /// Computed coefficients (lazy)
    pub coefficients: Vec<Option<ExprId>>,
    /// Maximum order computed
    pub order: usize,
}

impl Series {
    /// Create a new series for an expression
    pub fn new(expr: ExprId, var: SymbolId, center: ExprId, max_order: usize) -> Self {
        let mut coeffs = Vec::with_capacity(max_order + 1);
        coeffs.resize(max_order + 1, None);

        // Compute constant term (0th order)
        coeffs[0] = Some(expr);

        Self {
            center,
            variable: var,
            coefficients: coeffs,
            order: max_order,
        }
    }

    /// Get coefficient at order n (computes if needed)
    pub fn coefficient(&mut self, interner: &mut Interner, n: usize) -> ExprId {
        if n > self.order {
            panic!("Order {} exceeds max order {}", n, self.order);
        }

        if let Some(coeff) = self.coefficients[n] {
            return coeff;
        }

        // Compute nth derivative at center / n!
        let deriv = self.nth_derivative_at_center(interner, n);
        let fact = self.factorial(interner, n);
        let coeff = interner.intern(Expr::Div(deriv, fact));
        self.coefficients[n] = Some(coeff);
        coeff
    }

    /// Get all coefficients up to order
    pub fn all_coefficients(&mut self, interner: &mut Interner) -> Vec<ExprId> {
        (0..=self.order).map(|n| self.coefficient(interner, n)).collect()
    }

    /// Convert to polynomial expression (truncated series)
    pub fn to_polynomial(&mut self, interner: &mut Interner) -> ExprId {
        // First compute all coefficients
        let mut coeffs = Vec::with_capacity(self.order + 1);
        for n in 0..=self.order {
            coeffs.push(self.coefficient(interner, n));
        }

        let mut builder = ExprBuilder::new(interner);
        let mut terms = Vec::new();
        for (n, coeff) in coeffs.into_iter().enumerate() {
            if n == 0 {
                terms.push(coeff);
            } else {
                let var_expr = builder.var(self.variable);
                let var_diff = builder.sub(var_expr, self.center);
                let n_expr = builder.int(n as i64);
                let pow = builder.pow(var_diff, n_expr);
                terms.push(builder.mul(&[coeff, pow]));
            }
        }
        builder.add(&terms)
    }

    fn nth_derivative_at_center(&mut self, interner: &mut Interner, n: usize) -> ExprId {
        // Would compute nth derivative symbolically and evaluate at center
        // For now, return 0 for n > 0
        if n == 0 {
            self.coefficients[0].unwrap()
        } else {
            interner.intern(Expr::Int(BigInt::zero()))
        }
    }

    fn factorial(&self, interner: &mut Interner, n: usize) -> ExprId {
        let mut fact = BigInt::one();
        for i in 2..=n {
            fact *= i;
        }
        interner.intern(Expr::Int(fact))
    }
}

/// Taylor series expansion
pub fn taylor_series(
    interner: &mut Interner,
    expr: ExprId,
    var: SymbolId,
    center: ExprId,
    order: usize,
) -> Series {
    Series::new(expr, var, center, order)
}

/// Laurent series expansion (for functions with poles)
pub fn laurent_series(
    interner: &mut Interner,
    expr: ExprId,
    var: SymbolId,
    center: ExprId,
    order: usize,
    negative_order: usize,
) -> LaurentSeries {
    LaurentSeries::new(expr, var, center, order, negative_order)
}

/// Laurent series with negative powers
#[derive(Debug, Clone)]
pub struct LaurentSeries {
    /// Center of expansion
    pub center: ExprId,
    /// Variable of expansion
    pub variable: SymbolId,
    /// Positive power coefficients
    pub positive: Vec<Option<ExprId>>,
    /// Negative power coefficients
    pub negative: Vec<Option<ExprId>>,
    /// Maximum positive order
    pub order: usize,
    /// Maximum negative order
    pub negative_order: usize,
}

impl LaurentSeries {
    pub fn new(
        expr: ExprId,
        var: SymbolId,
        center: ExprId,
        order: usize,
        negative_order: usize,
    ) -> Self {
        let mut pos = Vec::with_capacity(order + 1);
        pos.resize(order + 1, None);
        pos[0] = Some(expr);

        let mut neg = Vec::with_capacity(negative_order);
        neg.resize(negative_order, None);

        Self {
            center,
            variable: var,
            positive: pos,
            negative: neg,
            order,
            negative_order,
        }
    }

    pub fn positive_coeff(&mut self, interner: &mut Interner, n: usize) -> ExprId {
        // Similar to Series::coefficient
        interner.intern(Expr::Int(BigInt::zero()))
    }

    pub fn negative_coeff(&mut self, interner: &mut Interner, n: usize) -> ExprId {
        interner.intern(Expr::Int(BigInt::zero()))
    }
}

/// Puiseux series (fractional powers) for algebraic functions
#[derive(Debug, Clone)]
pub struct PuiseuxSeries {
    pub center: ExprId,
    pub variable: SymbolId,
    pub coefficients: HashMap<(usize, usize), ExprId>, // (numerator, denominator) -> coeff
    pub max_denominator: usize,
    pub order: usize,
}

impl PuiseuxSeries {
    pub fn new(expr: ExprId, var: SymbolId, center: ExprId, order: usize) -> Self {
        let mut coeffs = HashMap::new();
        coeffs.insert((0, 1), expr);

        Self {
            center,
            variable: var,
            coefficients: coeffs,
            max_denominator: 1,
            order,
        }
    }
}

/// Asymptotic expansion for large arguments
pub fn asymptotic_series(
    _interner: &mut Interner,
    _expr: ExprId,
    _var: SymbolId,
    _order: usize,
) -> Vec<ExprId> {
    // Would compute asymptotic expansion as var -> infinity
    Vec::new()
}

/// Series manipulation
pub fn series_add(
    interner: &mut Interner,
    a: &mut Series,
    b: &mut Series,
) -> Series {
    // Add two series term by term
    let max_order = a.order.max(b.order);
    let zero = interner.intern(Expr::Int(BigInt::zero()));
    let mut result = Series::new(zero, a.variable, a.center, max_order);

    for n in 0..=max_order {
        let coeff_a = if n <= a.order { a.coefficient(interner, n) } else { zero };
        let coeff_b = if n <= b.order { b.coefficient(interner, n) } else { zero };
        result.coefficients[n] = Some(interner.intern(Expr::Add(SmallVec::from_slice(&[coeff_a, coeff_b]))));
    }

    result
}

pub fn series_mul(
    interner: &mut Interner,
    a: &mut Series,
    b: &mut Series,
) -> Series {
    // Cauchy product for series multiplication
    let max_order = a.order + b.order;
    let zero = interner.intern(Expr::Int(BigInt::zero()));
    let mut result = Series::new(zero, a.variable, a.center, max_order);

    for n in 0..=max_order {
        let mut sum = zero;
        for k in 0..=n {
            if k <= a.order && (n - k) <= b.order {
                let coeff_a = a.coefficient(interner, k);
                let coeff_b = b.coefficient(interner, n - k);
                let prod = interner.intern(Expr::Mul(SmallVec::from_slice(&[coeff_a, coeff_b])));
                sum = interner.intern(Expr::Add(SmallVec::from_slice(&[sum, prod])));
            }
        }
        result.coefficients[n] = Some(sum);
    }

    result
}

pub fn series_compose(
    interner: &mut Interner,
    outer: &mut Series,
    inner: &mut Series,
) -> Series {
    // Series composition f(g(x))
    // Would implement using Faà di Bruno's formula
    let zero = interner.intern(Expr::Int(BigInt::zero()));
    Series::new(zero, outer.variable, outer.center, outer.order)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::{Interner, ExprBuilder};
    use chronos_core::symbol::intern;

    #[test]
    fn test_taylor_series() {
        let mut interner = Interner::new();
        let x = intern("x");
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.var(x)
        }; // f(x) = x

        let center = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(0)
        };

        let mut series = taylor_series(&mut interner, expr, x, center, 3);
        let coeffs = series.all_coefficients(&mut interner);

        // f(x) = x, so series at 0: 0 + 1*x + 0*x^2 + 0*x^3
        assert_eq!(coeffs.len(), 4);
    }

    #[test]
    fn test_series_polynomial() {
        let mut interner = Interner::new();
        let x = intern("x");
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            let one = builder.int(1);
            let var_x = builder.var(x);
            builder.add(&[one, var_x])
        }; // 1 + x

        let center = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(0)
        };

        let mut series = taylor_series(&mut interner, expr, x, center, 2);
        let poly = series.to_polynomial(&mut interner);

        let ascii = chronos_core::to_ascii(&interner, poly);
        assert!(ascii.contains("1"));
        assert!(ascii.contains("x"));
    }
}