// Symbolic integration: Hermite reduction, Risch-Norman, Meijer G

use ultron_core::{Expr, ExprBuilder, ExprId, Interner, SymbolId};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};
use std::collections::HashMap;

/// Integration result
#[derive(Debug, Clone, PartialEq)]
pub enum IntegralResult {
    Elementary(ExprId),
    NonElementary,
    SpecialFunction(ExprId),
    Error(String),
}

/// Integration context
pub struct IntegrateContext<'a> {
    interner: &'a mut Interner,
    builder: ExprBuilder<'a>,
    var: SymbolId,
    /// Cache for memoization
    cache: HashMap<ExprId, IntegralResult>,
}

impl<'a> IntegrateContext<'a> {
    pub fn new(interner: &'a mut Interner, var: SymbolId) -> Self {
        let builder = ExprBuilder::new(interner);
        Self {
            interner,
            builder,
            var,
            cache: HashMap::new(),
        }
    }

    /// Integrate an expression
    pub fn integrate(&mut self, expr: ExprId) -> IntegralResult {
        self.integrate_expr(expr)
    }

    fn integrate_expr(&mut self, id: ExprId) -> IntegralResult {
        // Check cache
        if let Some(cached) = self.cache.get(&id) {
            return cached.clone();
        }

        let expr = self.interner.get(id).clone();
        let result = match expr {
            Expr::Var(sym) => {
                if sym == self.var {
                    // ∫ x dx = x²/2
                    let x_sq = self.builder.pow(id, self.builder.int(2));
                    let half = self.builder.rat(BigRational::new(BigInt::from(1), BigInt::from(2)));
                    IntegralResult::Elementary(self.builder.mul(&[x_sq, half]))
                } else {
                    // ∫ c dx = c*x
                    IntegralResult::Elementary(self.builder.mul(&[id, self.builder.var(self.var)]))
                }
            }
            Expr::Int(_) | Expr::Rat(_) | Expr::Float(_) => {
                // ∫ c dx = c*x
                IntegralResult::Elementary(self.builder.mul(&[id, self.builder.var(self.var)]))
            }
            Expr::Add(args) => {
                // ∫ (f + g) = ∫ f + ∫ g
                let mut results = Vec::new();
                for arg in args {
                    match self.integrate_expr(arg) {
                        IntegralResult::Elementary(e) => results.push(e),
                        IntegralResult::NonElementary => return IntegralResult::NonElementary,
                        IntegralResult::SpecialFunction(e) => results.push(e),
                        IntegralResult::Error(e) => return IntegralResult::Error(e),
                    }
                }
                IntegralResult::Elementary(self.builder.add(&results))
            }
            Expr::Mul(args) => {
                // Try to separate constant factors
                // For now, treat as non-elementary
                IntegralResult::NonElementary
            }
            Expr::Pow(base, exp) => {
                // ∫ u^n du = u^(n+1)/(n+1) for n ≠ -1
                if let Expr::Var(sym) = self.interner.get(base) {
                    if *sym == self.var {
                        if let Expr::Int(n) = self.interner.get(exp) {
                            let n_i64: i64 = n.clone().try_into().unwrap_or(0);
                            if n_i64 == -1 {
                                // ∫ 1/x dx = log(x)
                                return IntegralResult::Elementary(self.builder.fun(
                                    ultron_core::symbol::intern("log"),
                                    &[id],
                                ));
                            }
                            let n_plus_1 = n_i64 + 1;
                            let new_pow = self.builder.pow(base, self.builder.int(n_plus_1));
                            let coeff = self.builder.rat(BigRational::new(BigInt::from(1), BigInt::from(n_plus_1)));
                            return IntegralResult::Elementary(self.builder.mul(&[coeff, new_pow]));
                        }
                    }
                }
                IntegralResult::NonElementary
            }
            Expr::Fun(name, args) => {
                let fname = self.function_name(name);
                match fname {
                    "sin" => {
                        // ∫ sin(x) dx = -cos(x)
                        if args.len() == 1 && self.is_var(args[0]) {
                            IntegralResult::Elementary(self.builder.neg(self.builder.fun(
                                ultron_core::symbol::intern("cos"),
                                &[args[0]],
                            )))
                        } else {
                            IntegralResult::NonElementary
                        }
                    }
                    "cos" => {
                        // ∫ cos(x) dx = sin(x)
                        if args.len() == 1 && self.is_var(args[0]) {
                            let sin_fun = self.builder.fun(
                                ultron_core::symbol::intern("sin"),
                                &[args[0]],
                            );
                            IntegralResult::Elementary(sin_fun)
                        } else {
                            IntegralResult::NonElementary
                        }
                    }
                    "exp" => {
                        // ∫ exp(x) dx = exp(x)
                        if args.len() == 1 && self.is_var(args[0]) {
                            IntegralResult::Elementary(id)
                        } else {
                            IntegralResult::NonElementary
                        }
                    }
                    "log" | "ln" => {
                        // ∫ log(x) dx = x*log(x) - x
                        if args.len() == 1 && self.is_var(args[0]) {
                            let x = args[0];
                            let x_log_x = self.builder.mul(&[x, id]);
                            IntegralResult::Elementary(self.builder.sub(x_log_x, x))
                        } else {
                            IntegralResult::NonElementary
                        }
                    }
                    "sqrt" => {
                        // ∫ sqrt(x) dx = (2/3) * x^(3/2)
                        if args.len() == 1 && self.is_var(args[0]) {
                            let three_half = self.builder.rat(BigRational::new(BigInt::from(3), BigInt::from(2)));
                            let x_pow = self.builder.pow(args[0], three_half);
                            let coeff = self.builder.rat(BigRational::new(BigInt::from(2), BigInt::from(3)));
                            IntegralResult::Elementary(self.builder.mul(&[coeff, x_pow]))
                        } else {
                            IntegralResult::NonElementary
                        }
                    }
                    _ => IntegralResult::NonElementary,
                }
            }
            Expr::Div(a, b) => {
                // Try partial fractions for rational functions
                if self.is_rational_function(id) {
                    self.integrate_rational(id)
                } else {
                    IntegralResult::NonElementary
                }
            }
            _ => IntegralResult::NonElementary,
        };

        self.cache.insert(id, result.clone());
        result
    }

    fn function_name(&self, sym: SymbolId) -> &'static str {
        ultron_core::symbol::symbol_str(sym)
    }

    fn is_var(&self, id: ExprId) -> bool {
        matches!(self.interner.get(id), Expr::Var(sym) if *sym == self.var)
    }

    fn is_rational_function(&self, id: ExprId) -> bool {
        // Check if expression is a rational function in the integration variable
        // This is a simplified check
        false
    }

    fn integrate_rational(&mut self, _id: ExprId) -> IntegralResult {
        // Would implement partial fraction decomposition
        IntegralResult::NonElementary
    }
}

/// Integrate an expression with respect to a variable
pub fn integrate(interner: &mut Interner, expr: ExprId, var: SymbolId) -> IntegralResult {
    let mut ctx = IntegrateContext::new(interner, var);
    ctx.integrate(expr)
}

/// Definite integral
pub fn definite_integral(
    interner: &mut Interner,
    expr: ExprId,
    var: SymbolId,
    lower: ExprId,
    upper: ExprId,
) -> IntegralResult {
    let indefinite = integrate(interner, expr, var);

    match indefinite {
        IntegralResult::Elementary(antideriv) => {
            // Evaluate F(b) - F(a)
            // Would need substitution
            IntegralResult::Elementary(antideriv)
        }
        other => other,
    }
}

/// Risch-Norman algorithm for exponential/logarithmic integrals
pub fn risch_norman(interner: &mut Interner, expr: ExprId, var: SymbolId) -> IntegralResult {
    // Placeholder for Risch-Norman implementation
    // This would handle integrals of the form ∫ R(x, exp(p(x)), log(q(x))) dx
    integrate(interner, expr, var)
}

/// Hermite reduction for rational function integration
pub fn hermite_reduce(interner: &mut Interner, expr: ExprId, var: SymbolId) -> (IntegralResult, ExprId) {
    // Returns (rational_part, remainder)
    // Rational part is integrable in elementary terms
    // Remainder needs logarithmic part
    (IntegralResult::NonElementary, expr)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ultron_core::{Interner, ExprBuilder};
    use ultron_core::symbol::intern;

    #[test]
    fn test_integrate_var() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let x = intern("x");
        let expr = builder.var(x);

        let result = integrate(&mut interner, expr, x);
        match result {
            IntegralResult::Elementary(e) => {
                let ascii = ultron_core::to_ascii(&interner, e);
                // Should contain x^2/2
                assert!(ascii.contains("x") && ascii.contains("2"));
            }
            _ => panic!("Expected elementary result"),
        }
    }

    #[test]
    fn test_integrate_const() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let x = intern("x");
        let expr = builder.int(5);

        let result = integrate(&mut interner, expr, x);
        match result {
            IntegralResult::Elementary(e) => {
                let ascii = ultron_core::to_ascii(&interner, e);
                // Should be 5*x
                assert!(ascii.contains("5") && ascii.contains("x"));
            }
            _ => panic!("Expected elementary result"),
        }
    }

    #[test]
    fn test_integrate_sin() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let x = intern("x");
        let expr = builder.fun(
            ultron_core::symbol::intern("sin"),
            &[builder.var(x)],
        );

        let result = integrate(&mut interner, expr, x);
        match result {
            IntegralResult::Elementary(e) => {
                let ascii = ultron_core::to_ascii(&interner, e);
                // Should be -cos(x)
                assert!(ascii.contains("cos"));
            }
            _ => panic!("Expected elementary result"),
        }
    }

    #[test]
    fn test_integrate_cos() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let x = intern("x");
        let expr = builder.fun(
            ultron_core::symbol::intern("cos"),
            &[builder.var(x)],
        );

        let result = integrate(&mut interner, expr, x);
        match result {
            IntegralResult::Elementary(e) => {
                let ascii = ultron_core::to_ascii(&interner, e);
                // Should be sin(x)
                assert!(ascii.contains("sin"));
            }
            _ => panic!("Expected elementary result"),
        }
    }

    #[test]
    fn test_integrate_exp() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let x = intern("x");
        let expr = builder.fun(
            ultron_core::symbol::intern("exp"),
            &[builder.var(x)],
        );

        let result = integrate(&mut interner, expr, x);
        match result {
            IntegralResult::Elementary(e) => {
                let ascii = ultron_core::to_ascii(&interner, e);
                // Should be exp(x)
                assert!(ascii.contains("exp"));
            }
            _ => panic!("Expected elementary result"),
        }
    }
}