// Forward-mode automatic differentiation on expression DAG

use chronos_core::{Expr, ExprBuilder, ExprId, Interner, SymbolId};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};
use smallvec::SmallVec;

/// Differentiation context
pub struct DiffContext<'a> {
    interner: &'a mut Interner,
    var: SymbolId,
}

impl<'a> DiffContext<'a> {
    pub fn new(interner: &'a mut Interner, var: SymbolId) -> Self {
        Self { interner, var }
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
                    self.interner.intern(Expr::Int(BigInt::from(1)))
                } else {
                    self.interner.intern(Expr::Int(BigInt::from(0)))
                }
            }
            Expr::Int(_) | Expr::Rat(_) | Expr::Float(_) => {
                self.interner.intern(Expr::Int(BigInt::from(0)))
            }

            Expr::Add(args) => {
                let diffs: Vec<ExprId> = args.iter().map(|a| self.diff_expr(*a)).collect();
                let mut builder = ExprBuilder::new(self.interner);
                builder.add(&diffs)
            }

            Expr::Mul(args) => {
                // Product rule: sum of (diff_i * prod_{j≠i} arg_j)
                let n = args.len();
                if n == 0 {
                    return self.interner.intern(Expr::Int(BigInt::from(0)));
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
                    let mut builder = ExprBuilder::new(self.interner);
                    terms.push(builder.mul(&prod));
                }
                let mut builder = ExprBuilder::new(self.interner);
                builder.add(&terms)
            }

            Expr::Pow(base, exp) => {
                // d/dx (u^v) = u^v * (v' * ln(u) + v * u'/u)
                // For constant exponent: d/dx (u^n) = n * u^(n-1) * u'
                if let Expr::Int(n) = self.interner.get(exp) {
                    if let Ok(n_i64) = n.clone().try_into() {
                        if n_i64 == 0 {
                            return self.interner.intern(Expr::Int(BigInt::from(0)));
                        }
                        if n_i64 == 1 {
                            return self.diff_expr(base);
                        }
                        let du = self.diff_expr(base);
                        let n_minus_1 = n_i64 - 1;
                        let mut builder = ExprBuilder::new(self.interner);
                        let n_minus_1_expr = builder.int(n_minus_1);
                        let pow = builder.pow(base, n_minus_1_expr);
                        let coeff = builder.int(n_i64);
                        return builder.mul(&[coeff, pow, du]);
                    }
                }

                // General case: u^v * (v' * ln(u) + v * u'/u)
                let v_prime = self.diff_expr(exp);
                let u_prime = self.diff_expr(base);
                let ln_name = chronos_core::symbol::intern("log");
                let mut builder = ExprBuilder::new(self.interner);
                let ln_u = builder.fun(ln_name, &[base]);
                let v_over_u = builder.div(exp, base);
                let term1 = builder.mul(&[v_prime, ln_u]);
                let term2 = builder.mul(&[exp, v_over_u]);
                let inner = builder.add(&[term1, term2]);
                let uv = builder.pow(base, exp);
                builder.mul(&[uv, inner])
            }

            Expr::Fun(name, args) => {
                // Chain rule for common functions
                match self.function_name(name) {
                    "sin" => {
                        // d/dx sin(u) = cos(u) * u'
                        let u = args[0];
                        let cos_name = chronos_core::symbol::intern("cos");
                        let du = self.diff_expr(u);
                        let mut builder = ExprBuilder::new(self.interner);
                        let cos_u = builder.fun(cos_name, &[u]);
                        builder.mul(&[cos_u, du])
                    }
                    "cos" => {
                        // d/dx cos(u) = -sin(u) * u'
                        let u = args[0];
                        let sin_name = chronos_core::symbol::intern("sin");
                        let du = self.diff_expr(u);
                        let mut builder = ExprBuilder::new(self.interner);
                        let sin_u = builder.fun(sin_name, &[u]);
                        let mul_result = builder.mul(&[sin_u, du]);
                        builder.neg(mul_result)
                    }
                    "tan" => {
                        // d/dx tan(u) = sec^2(u) * u'
                        let u = args[0];
                        let sec_name = chronos_core::symbol::intern("sec");
                        let du = self.diff_expr(u);
                        let mut builder = ExprBuilder::new(self.interner);
                        let sec_u = builder.fun(sec_name, &[u]);
                        let two = builder.int(2);
                        let sec_sq = builder.pow(sec_u, two);
                        builder.mul(&[sec_sq, du])
                    }
                    "asin" => {
                        // d/dx asin(u) = u' / sqrt(1 - u^2)
                        let u = args[0];
                        let sqrt_name = chronos_core::symbol::intern("sqrt");
                        let du = self.diff_expr(u);
                        let mut builder = ExprBuilder::new(self.interner);
                        let two = builder.int(2);
                        let u_sq = builder.pow(u, two);
                        let one = builder.int(1);
                        let one_minus = builder.sub(one, u_sq);
                        let sqrt = builder.fun(sqrt_name, &[one_minus]);
                        builder.div(du, sqrt)
                    }
                    "acos" => {
                        // d/dx acos(u) = -u' / sqrt(1 - u^2)
                        let u = args[0];
                        let sqrt_name = chronos_core::symbol::intern("sqrt");
                        let du = self.diff_expr(u);
                        let mut builder = ExprBuilder::new(self.interner);
                        let two = builder.int(2);
                        let u_sq = builder.pow(u, two);
                        let one = builder.int(1);
                        let one_minus = builder.sub(one, u_sq);
                        let sqrt = builder.fun(sqrt_name, &[one_minus]);
                        let div_result = builder.div(du, sqrt);
                        builder.neg(div_result)
                    }
                    "atan" => {
                        // d/dx atan(u) = u' / (1 + u^2)
                        let u = args[0];
                        let du = self.diff_expr(u);
                        let mut builder = ExprBuilder::new(self.interner);
                        let two = builder.int(2);
                        let u_sq = builder.pow(u, two);
                        let one = builder.int(1);
                        let one_plus = builder.add(&[one, u_sq]);
                        builder.div(du, one_plus)
                    }
                    "exp" => {
                        // d/dx exp(u) = exp(u) * u'
                        let u = args[0];
                        let du = self.diff_expr(u);
                        let mut builder = ExprBuilder::new(self.interner);
                        let exp_u = builder.fun(name, &[u]);
                        builder.mul(&[exp_u, du])
                    }
                    "log" | "ln" => {
                        // d/dx log(u) = u' / u
                        let u = args[0];
                        let du = self.diff_expr(u);
                        let mut builder = ExprBuilder::new(self.interner);
                        builder.div(du, u)
                    }
                    "sqrt" => {
                        // d/dx sqrt(u) = u' / (2*sqrt(u))
                        let u = args[0];
                        let sqrt_name = chronos_core::symbol::intern("sqrt");
                        let du = self.diff_expr(u);
                        let mut builder = ExprBuilder::new(self.interner);
                        let sqrt_u = builder.fun(sqrt_name, &[u]);
                        let two = builder.int(2);
                        let two_sqrt = builder.mul(&[two, sqrt_u]);
                        builder.div(du, two_sqrt)
                    }
                    "abs" => {
                        // d/dx abs(u) = sign(u) * u'
                        let u = args[0];
                        let sign_name = chronos_core::symbol::intern("sign");
                        let du = self.diff_expr(u);
                        let mut builder = ExprBuilder::new(self.interner);
                        let sign_u = builder.fun(sign_name, &[u]);
                        builder.mul(&[sign_u, du])
                    }
                    _ => {
                        // Unknown function - return derivative as formal Deriv node
                        let mut builder = ExprBuilder::new(self.interner);
                        builder.deriv(id, self.var)
                    }
                }
            }

            Expr::Neg(e) => {
                let de = self.diff_expr(e);
                let mut builder = ExprBuilder::new(self.interner);
                builder.neg(de)
            }

            Expr::Sub(a, b) => {
                let da = self.diff_expr(a);
                let db = self.diff_expr(b);
                let mut builder = ExprBuilder::new(self.interner);
                builder.sub(da, db)
            }

            Expr::Div(a, b) => {
                // Quotient rule: (a'b - ab') / b^2
                let da = self.diff_expr(a);
                let db = self.diff_expr(b);
                let mut builder = ExprBuilder::new(self.interner);
                let term1 = builder.mul(&[da, b]);
                let term2 = builder.mul(&[a, db]);
                let num = builder.sub(term1, term2);
                let two = builder.int(2);
                let den = builder.pow(b, two);
                builder.div(num, den)
            }

            Expr::Deriv(e, var) => {
                // Higher-order derivative
                if var == self.var {
                    // d²/dx²
                    self.diff_expr(e)
                } else {
                    // Mixed partial - keep as formal derivative
                    let mut builder = ExprBuilder::new(self.interner);
                    builder.deriv(e, self.var)
                }
            }

            Expr::Integral(e, var, lower, upper) => {
                // Leibniz integral rule
                // d/dx ∫_{a(x)}^{b(x)} f(t) dt = f(b(x))*b'(x) - f(a(x))*a'(x) + ∫ ∂f/∂x dt
                let mut result = self.interner.intern(Expr::Int(BigInt::from(0)));

                if let Some(upper_expr) = upper {
                    let f_at_upper = self.substitute_var(e, var, upper_expr);
                    let upper_prime = self.diff_expr(upper_expr);
                    let mut builder = ExprBuilder::new(self.interner);
                    let term = builder.mul(&[f_at_upper, upper_prime]);
                    result = builder.add(&[result, term]);
                }

                if let Some(lower_expr) = lower {
                    let f_at_lower = self.substitute_var(e, var, lower_expr);
                    let lower_prime = self.diff_expr(lower_expr);
                    let mut builder = ExprBuilder::new(self.interner);
                    let term = builder.mul(&[f_at_lower, lower_prime]);
                    result = builder.sub(result, term);
                }

                // Partial derivative inside integral (if integrand depends on x)
                // For now, skip this term as it requires detecting dependency

                result
            }

            Expr::Limit(e, var, point, dir) => {
                // Limit derivative is complex - keep as formal derivative
                let mut builder = ExprBuilder::new(self.interner);
                builder.deriv(id, self.var)
            }

            Expr::Matrix(rows) => {
                let mut diff_rows = Vec::new();
                for row in rows {
                    let diff_row: Vec<ExprId> = row.iter().map(|e| self.diff_expr(*e)).collect();
                    diff_rows.push(diff_row);
                }
                let mut builder = ExprBuilder::new(self.interner);
                builder.intern(Expr::Matrix(diff_rows))
            }

            Expr::Piecewise(pairs) => {
                let mut diff_pairs = Vec::new();
                for (cond, body) in pairs {
                    let dbody = self.diff_expr(body);
                    diff_pairs.push((cond, dbody));
                }
                let mut builder = ExprBuilder::new(self.interner);
                builder.intern(Expr::Piecewise(diff_pairs.into()))
            }
        }
    }

    fn function_name(&self, sym: SymbolId) -> &'static str {
        chronos_core::symbol::symbol_str(sym)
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
    use chronos_core::{Interner, ExprBuilder};
    use chronos_core::symbol::intern;

    #[test]
    fn test_diff_var() {
        let mut interner = Interner::new();
        let x = intern("x");
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.var(x)
        };

        let deriv = differentiate(&mut interner, expr, x);
        let ascii = chronos_core::to_ascii(&interner, deriv);
        assert_eq!(ascii, "1");
    }

    #[test]
    fn test_diff_const() {
        let mut interner = Interner::new();
        let x = intern("x");
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(5)
        };

        let deriv = differentiate(&mut interner, expr, x);
        let ascii = chronos_core::to_ascii(&interner, deriv);
        assert_eq!(ascii, "0");
    }

    #[test]
    fn test_diff_pow() {
        let mut interner = Interner::new();
        let x = intern("x");
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            let var_x = builder.var(x);
            let two = builder.int(2);
            builder.pow(var_x, two)
        };

        let deriv = differentiate(&mut interner, expr, x);
        let ascii = chronos_core::to_ascii(&interner, deriv);
        // Should be 2*x
        assert!(ascii.contains("2"));
        assert!(ascii.contains("x"));
    }

    #[test]
    fn test_diff_sin() {
        let mut interner = Interner::new();
        let x = intern("x");
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            let var_x = builder.var(x);
            builder.fun(
                chronos_core::symbol::intern("sin"),
                &[var_x],
            )
        };

        let deriv = differentiate(&mut interner, expr, x);
        let ascii = chronos_core::to_ascii(&interner, deriv);
        assert!(ascii.contains("cos"));
    }

    #[test]
    fn test_diff_exp() {
        let mut interner = Interner::new();
        let x = intern("x");
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            let var_x = builder.var(x);
            builder.fun(
                chronos_core::symbol::intern("exp"),
                &[var_x],
            )
        };

        let deriv = differentiate(&mut interner, expr, x);
        let ascii = chronos_core::to_ascii(&interner, deriv);
        assert!(ascii.contains("exp"));
    }

    #[test]
    fn test_diff_log() {
        let mut interner = Interner::new();
        let x = intern("x");
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            let var_x = builder.var(x);
            builder.fun(
                chronos_core::symbol::intern("log"),
                &[var_x],
            )
        };

        let deriv = differentiate(&mut interner, expr, x);
        let ascii = chronos_core::to_ascii(&interner, deriv);
        // Pretty printer adds parentheses: "(1) / (x)" - this is correct mathematically
        assert!(ascii.contains("1") && ascii.contains("x") && ascii.contains("/"));
    }
}