// Forward-mode automatic differentiation on expression DAG

use ultron_core::{Expr, ExprBuilder, ExprId, Interner, SymbolId};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};

/// Differentiation context
pub struct DiffContext<'a> {
    interner: &'a mut Interner,
    builder: ExprBuilder<'a>,
    var: SymbolId,
}

impl<'a> DiffContext<'a> {
    pub fn new(interner: &'a mut Interner, var: SymbolId) -> Self {
        let builder = ExprBuilder::new(interner);
        Self { interner, builder, var }
    }

    /// Differentiate an expression with respect to the variable
    pub fn diff(&mut self, expr: ExprId) -> ExprId {
        self.diff_expr(expr)
    }

    fn diff_expr(&mut self, id: ExprId) -> ExprId {
        let expr = self.interner.get(id).clone();
        match expr {
            Expr::Var(sym) => {
                if sym == self.var {
                    self.builder.int(1)
                } else {
                    self.builder.int(0)
                }
            }
            Expr::Int(_) | Expr::Rat(_) | Expr::Float(_) => self.builder.int(0),

            Expr::Add(args) => {
                let diffs: Vec<ExprId> = args.iter().map(|a| self.diff_expr(*a)).collect();
                self.builder.add(&diffs)
            }

            Expr::Mul(args) => {
                // Product rule: sum of (diff_i * prod_{j≠i} arg_j)
                let n = args.len();
                if n == 0 {
                    return self.builder.int(0);
                }
                if n == 1 {
                    return self.diff_expr(args[0]);
                }

                let mut terms = Vec::with_capacity(n);
                for i in 0..n {
                    let mut prod = Vec::with_capacity(n);
                    for j in 0..n {
                        if i == j {
                            prod.push(self.diff_expr(args[i]));
                        } else {
                            prod.push(args[j]);
                        }
                    }
                    terms.push(self.builder.mul(&prod));
                }
                self.builder.add(&terms)
            }

            Expr::Pow(base, exp) => {
                // d/dx (u^v) = u^v * (v' * ln(u) + v * u'/u)
                // For constant exponent: d/dx (u^n) = n * u^(n-1) * u'
                if let Expr::Int(n) = self.interner.get(exp) {
                    if let Ok(n_i64) = n.clone().try_into() {
                        if n_i64 == 0 {
                            return self.builder.int(0);
                        }
                        if n_i64 == 1 {
                            return self.diff_expr(base);
                        }
                        let n_minus_1 = self.builder.int(n_i64 - 1);
                        let pow = self.builder.pow(base, n_minus_1);
                        let coeff = self.builder.int(n_i64);
                        let du = self.diff_expr(base);
                        return self.builder.mul(&[coeff, pow, du]);
                    }
                }

                // General case: u^v * (v' * ln(u) + v * u'/u)
                let ln_u = self.builder.fun(
                    ultron_core::symbol::intern("log"),
                    &[base],
                );
                let v_prime = self.diff_expr(exp);
                let u_prime = self.diff_expr(base);
                let v_over_u = self.builder.div(exp, base);
                let inner = self.builder.add(&[
                    self.builder.mul(&[v_prime, ln_u]),
                    self.builder.mul(&[exp, v_over_u]),
                ]);
                let uv = self.builder.pow(base, exp);
                self.builder.mul(&[uv, inner])
            }

            Expr::Fun(name, args) => {
                // Chain rule for common functions
                match self.function_name(name) {
                    "sin" => {
                        // d/dx sin(u) = cos(u) * u'
                        let u = args[0];
                        let cos_u = self.builder.fun(
                            ultron_core::symbol::intern("cos"),
                            &[u],
                        );
                        let du = self.diff_expr(u);
                        self.builder.mul(&[cos_u, du])
                    }
                    "cos" => {
                        // d/dx cos(u) = -sin(u) * u'
                        let u = args[0];
                        let sin_u = self.builder.fun(
                            ultron_core::symbol::intern("sin"),
                            &[u],
                        );
                        let du = self.diff_expr(u);
                        self.builder.neg(self.builder.mul(&[sin_u, du]))
                    }
                    "tan" => {
                        // d/dx tan(u) = sec^2(u) * u'
                        let u = args[0];
                        let sec_u = self.builder.fun(
                            ultron_core::symbol::intern("sec"),
                            &[u],
                        );
                        let sec_sq = self.builder.pow(sec_u, self.builder.int(2));
                        let du = self.diff_expr(u);
                        self.builder.mul(&[sec_sq, du])
                    }
                    "asin" => {
                        // d/dx asin(u) = u' / sqrt(1 - u^2)
                        let u = args[0];
                        let u_sq = self.builder.pow(u, self.builder.int(2));
                        let one_minus = self.builder.sub(self.builder.int(1), u_sq);
                        let sqrt = self.builder.fun(
                            ultron_core::symbol::intern("sqrt"),
                            &[one_minus],
                        );
                        let du = self.diff_expr(u);
                        self.builder.div(du, sqrt)
                    }
                    "acos" => {
                        // d/dx acos(u) = -u' / sqrt(1 - u^2)
                        let u = args[0];
                        let u_sq = self.builder.pow(u, self.builder.int(2));
                        let one_minus = self.builder.sub(self.builder.int(1), u_sq);
                        let sqrt = self.builder.fun(
                            ultron_core::symbol::intern("sqrt"),
                            &[one_minus],
                        );
                        let du = self.diff_expr(u);
                        self.builder.neg(self.builder.div(du, sqrt))
                    }
                    "atan" => {
                        // d/dx atan(u) = u' / (1 + u^2)
                        let u = args[0];
                        let u_sq = self.builder.pow(u, self.builder.int(2));
                        let one_plus = self.builder.add(&[self.builder.int(1), u_sq]);
                        let du = self.diff_expr(u);
                        self.builder.div(du, one_plus)
                    }
                    "exp" => {
                        // d/dx exp(u) = exp(u) * u'
                        let u = args[0];
                        let exp_u = self.builder.fun(name, &[u]);
                        let du = self.diff_expr(u);
                        self.builder.mul(&[exp_u, du])
                    }
                    "log" | "ln" => {
                        // d/dx log(u) = u' / u
                        let u = args[0];
                        let du = self.diff_expr(u);
                        self.builder.div(du, u)
                    }
                    "sqrt" => {
                        // d/dx sqrt(u) = u' / (2*sqrt(u))
                        let u = args[0];
                        let sqrt_u = self.builder.fun(name, &[u]);
                        let two_sqrt = self.builder.mul(&[self.builder.int(2), sqrt_u]);
                        let du = self.diff_expr(u);
                        self.builder.div(du, two_sqrt)
                    }
                    "abs" => {
                        // d/dx abs(u) = sign(u) * u'
                        let u = args[0];
                        let sign_u = self.builder.fun(
                            ultron_core::symbol::intern("sign"),
                            &[u],
                        );
                        let du = self.diff_expr(u);
                        self.builder.mul(&[sign_u, du])
                    }
                    _ => {
                        // Unknown function - return derivative as formal Deriv node
                        self.builder.deriv(id, self.var)
                    }
                }
            }

            Expr::Neg(e) => self.builder.neg(self.diff_expr(e)),

            Expr::Sub(a, b) => {
                let da = self.diff_expr(a);
                let db = self.diff_expr(b);
                self.builder.sub(da, db)
            }

            Expr::Div(a, b) => {
                // Quotient rule: (a'b - ab') / b^2
                let da = self.diff_expr(a);
                let db = self.diff_expr(b);
                let num = self.builder.sub(
                    self.builder.mul(&[da, b]),
                    self.builder.mul(&[a, db]),
                );
                let den = self.builder.pow(b, self.builder.int(2));
                self.builder.div(num, den)
            }

            Expr::Deriv(e, var) => {
                // Higher-order derivative
                if var == self.var {
                    // d²/dx²
                    self.diff_expr(e)
                } else {
                    // Mixed partial - keep as formal derivative
                    self.builder.deriv(e, self.var)
                }
            }

            Expr::Integral(e, var, lower, upper) => {
                // Leibniz integral rule
                // d/dx ∫_{a(x)}^{b(x)} f(t) dt = f(b(x))*b'(x) - f(a(x))*a'(x) + ∫ ∂f/∂x dt
                let mut result = self.builder.int(0);

                if let Some(upper_expr) = upper {
                    let f_at_upper = self.substitute_var(e, var, upper_expr);
                    let upper_prime = self.diff_expr(upper_expr);
                    result = self.builder.add(&[
                        result,
                        self.builder.mul(&[f_at_upper, upper_prime]),
                    ]);
                }

                if let Some(lower_expr) = lower {
                    let f_at_lower = self.substitute_var(e, var, lower_expr);
                    let lower_prime = self.diff_expr(lower_expr);
                    result = self.builder.sub(result, self.builder.mul(&[f_at_lower, lower_prime]));
                }

                // Partial derivative inside integral (if integrand depends on x)
                // For now, skip this term as it requires detecting dependency

                result
            }

            Expr::Limit(e, var, point, dir) => {
                // Limit derivative is complex - keep as formal derivative
                self.builder.deriv(id, self.var)
            }

            Expr::Matrix(rows) => {
                let mut diff_rows = Vec::new();
                for row in rows {
                    let diff_row: Vec<ExprId> = row.iter().map(|e| self.diff_expr(*e)).collect();
                    diff_rows.push(diff_row);
                }
                self.builder.intern(Expr::Matrix(diff_rows))
            }

            Expr::Piecewise(pairs) => {
                let mut diff_pairs = Vec::new();
                for (cond, body) in pairs {
                    let dbody = self.diff_expr(body);
                    diff_pairs.push((cond, dbody));
                }
                self.builder.intern(Expr::Piecewise(diff_pairs.into()))
            }
        }
    }

    fn function_name(&self, sym: SymbolId) -> &'static str {
        ultron_core::symbol::symbol_str(sym)
    }

    fn substitute_var(&mut self, expr: ExprId, var: SymbolId, replacement: ExprId) -> ExprId {
        // Simple substitution - would need a proper substitution function
        // For now, return the original expression if var != self.var
        if var != self.var {
            expr
        } else {
            replacement
        }
    }
}

/// Differentiate an expression with respect to a variable
pub fn differentiate(interner: &mut Interner, expr: ExprId, var: SymbolId) -> ExprId {
    let mut ctx = DiffContext::new(interner, var);
    ctx.diff(expr)
}

/// Compute nth derivative
pub fn nth_derivative(interner: &mut Interner, expr: ExprId, var: SymbolId, n: usize) -> ExprId {
    let mut result = expr;
    for _ in 0..n {
        result = differentiate(interner, result, var);
    }
    result
}

/// Partial derivative with respect to multiple variables
pub fn partial_derivative(
    interner: &mut Interner,
    expr: ExprId,
    vars: &[SymbolId],
) -> ExprId {
    let mut result = expr;
    for &var in vars {
        result = differentiate(interner, result, var);
    }
    result
}

/// Gradient (vector of partial derivatives)
pub fn gradient(
    interner: &mut Interner,
    expr: ExprId,
    vars: &[SymbolId],
) -> Vec<ExprId> {
    vars.iter()
        .map(|&var| differentiate(interner, expr, var))
        .collect()
}

/// Hessian matrix (matrix of second partial derivatives)
pub fn hessian(
    interner: &mut Interner,
    expr: ExprId,
    vars: &[SymbolId],
) -> Vec<Vec<ExprId>> {
    let n = vars.len();
    let mut hess = Vec::with_capacity(n);
    for i in 0..n {
        let mut row = Vec::with_capacity(n);
        for j in 0..n {
            let deriv = partial_derivative(interner, expr, &[vars[i], vars[j]]);
            row.push(deriv);
        }
        hess.push(row);
    }
    hess
}

#[cfg(test)]
mod tests {
    use super::*;
    use ultron_core::{Interner, ExprBuilder};
    use ultron_core::symbol::intern;

    #[test]
    fn test_diff_var() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let x = intern("x");
        let expr = builder.var(x);

        let deriv = differentiate(&mut interner, expr, x);
        let ascii = ultron_core::to_ascii(&interner, deriv);
        assert_eq!(ascii, "1");
    }

    #[test]
    fn test_diff_const() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let x = intern("x");
        let expr = builder.int(5);

        let deriv = differentiate(&mut interner, expr, x);
        let ascii = ultron_core::to_ascii(&interner, deriv);
        assert_eq!(ascii, "0");
    }

    #[test]
    fn test_diff_pow() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let x = intern("x");
        let expr = builder.pow(builder.var(x), builder.int(2));

        let deriv = differentiate(&mut interner, expr, x);
        let ascii = ultron_core::to_ascii(&interner, deriv);
        // Should be 2*x
        assert!(ascii.contains("2"));
        assert!(ascii.contains("x"));
    }

    #[test]
    fn test_diff_sin() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let x = intern("x");
        let expr = builder.fun(
            ultron_core::symbol::intern("sin"),
            &[builder.var(x)],
        );

        let deriv = differentiate(&mut interner, expr, x);
        let ascii = ultron_core::to_ascii(&interner, deriv);
        assert!(ascii.contains("cos"));
    }

    #[test]
    fn test_diff_exp() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let x = intern("x");
        let expr = builder.fun(
            ultron_core::symbol::intern("exp"),
            &[builder.var(x)],
        );

        let deriv = differentiate(&mut interner, expr, x);
        let ascii = ultron_core::to_ascii(&interner, deriv);
        assert!(ascii.contains("exp"));
    }

    #[test]
    fn test_diff_log() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let x = intern("x");
        let expr = builder.fun(
            ultron_core::symbol::intern("log"),
            &[builder.var(x)],
        );

        let deriv = differentiate(&mut interner, expr, x);
        let ascii = ultron_core::to_ascii(&interner, deriv);
        assert_eq!(ascii, "1 / x");
    }
}