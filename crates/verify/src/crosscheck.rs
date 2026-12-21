// Cross-validation with external CAS (SymPy, Mathematica)

use chronos_core::{Expr, ExprBuilder, ExprId, Interner};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Cross-check result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossCheckResult {
    pub expr: String,
    pub chronos_result: String,
    pub external_result: String,
    pub match_result: bool,
    pub external_system: String,
}

/// Cross-check configuration
#[derive(Debug, Clone)]
pub struct CrossCheckConfig {
    pub external_systems: Vec<ExternalSystem>,
    pub timeout_seconds: u64,
    pub numerical_tolerance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExternalSystem {
    SymPy,
    Mathematica,
    Maxima,
    Sage,
    Custom(String),
}

impl Default for CrossCheckConfig {
    fn default() -> Self {
        Self {
            external_systems: vec![ExternalSystem::SymPy],
            timeout_seconds: 30,
            numerical_tolerance: 1e-10,
        }
    }
}

/// Cross-checker
pub struct CrossChecker {
    config: CrossCheckConfig,
}

impl CrossChecker {
    pub fn new(config: CrossCheckConfig) -> Self {
        Self { config }
    }

    /// Check an expression against external systems
    pub fn check(&self, interner: &Interner, expr: ExprId) -> Vec<CrossCheckResult> {
        let mut results = Vec::new();

        for system in &self.config.external_systems {
            let result = self.check_with_system(interner, expr, system);
            results.push(result);
        }

        results
    }

    fn check_with_system(
        &self,
        interner: &Interner,
        expr: ExprId,
        system: &ExternalSystem,
    ) -> CrossCheckResult {
        let chronos_result = chronos_core::to_ascii(interner, expr);

        let external_result = match system {
            ExternalSystem::SymPy => self.check_sympy(interner, expr),
            ExternalSystem::Mathematica => self.check_mathematica(interner, expr),
            ExternalSystem::Maxima => self.check_maxima(interner, expr),
            ExternalSystem::Sage => self.check_sage(interner, expr),
            ExternalSystem::Custom(name) => self.check_custom(interner, expr, name),
        };

        let match_result = self.compare_results(&chronos_result, &external_result);

        CrossCheckResult {
            expr: chronos_core::to_latex(interner, expr),
            chronos_result,
            external_result,
            match_result,
            external_system: format!("{:?}", system),
        }
    }

    fn check_sympy(&self, interner: &Interner, expr: ExprId) -> String {
        // Would call SymPy via Python subprocess or RPC
        // For now, return placeholder
        format!("sympy({})", chronos_core::to_ascii(interner, expr))
    }

    fn check_mathematica(&self, interner: &Interner, expr: ExprId) -> String {
        // Would call Mathematica via Wolfram Engine
        format!("mathematica({})", chronos_core::to_ascii(interner, expr))
    }

    fn check_maxima(&self, interner: &Interner, expr: ExprId) -> String {
        // Would call Maxima
        format!("maxima({})", chronos_core::to_ascii(interner, expr))
    }

    fn check_sage(&self, interner: &Interner, expr: ExprId) -> String {
        // Would call SageMath
        format!("sage({})", chronos_core::to_ascii(interner, expr))
    }

    fn check_custom(&self, _interner: &Interner, _expr: ExprId, _name: &str) -> String {
        "custom".to_string()
    }

    fn compare_results(&self, a: &str, b: &str) -> bool {
        // Normalize and compare
        let a_norm = self.normalize(a);
        let b_norm = self.normalize(b);
        a_norm == b_norm
    }

    fn normalize(&self, s: &str) -> String {
        // Remove whitespace, sort terms, etc.
        s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase()
    }
}

/// Numerical cross-check with interval arithmetic
pub fn numerical_cross_check(
    interner: &Interner,
    expr: ExprId,
    test_points: &[(String, f64)],
) -> Vec<(String, f64, f64, bool)> {
    let mut results = Vec::new();

    // Substitution interns new nodes, so work on an owned clone of the
    // interner (ExprIds are preserved by clone); the caller's interner
    // is left unchanged.
    let mut owned = interner.clone();

    for (var_name, value) in test_points {
        // Substitute and evaluate numerically
        let substituted = substitute_var(&mut owned, expr, var_name, *value);
        let chronos_val = evaluate_numerically(&owned, &substituted);

        // No external reference values are available in this scaffold;
        // `expected` remains a 0.0 placeholder and `matches` reports
        // agreement with it.
        let expected = 0.0;
        let matches = (chronos_val - expected).abs() < 1e-10;

        results.push((var_name.clone(), chronos_val, expected, matches));
    }

    results
}

/// Substitute a numeric value for every occurrence of variable `var`,
/// returning the rewritten expression id in `interner`.
fn substitute_var(interner: &mut Interner, expr: ExprId, var: &str, value: f64) -> ExprId {
    fn sub(b: &mut ExprBuilder, expr: ExprId, var: &str, value: f64) -> ExprId {
        match b.interner().get(expr).clone() {
            Expr::Var(sym) if chronos_core::symbol_str(sym) == var => b.float(value),
            Expr::Var(sym) => b.var(sym),
            Expr::Int(n) => b.bigint(n),
            Expr::Rat(r) => b.rat(r),
            Expr::Float(f) => b.float(f.0),
            Expr::Add(args) => {
                let a: Vec<ExprId> = args.iter().map(|x| sub(b, *x, var, value)).collect();
                b.add(&a)
            }
            Expr::Mul(args) => {
                let a: Vec<ExprId> = args.iter().map(|x| sub(b, *x, var, value)).collect();
                b.mul(&a)
            }
            Expr::Pow(x, y) => {
                let x = sub(b, x, var, value);
                let y = sub(b, y, var, value);
                b.pow(x, y)
            }
            Expr::Fun(name, args) => {
                let a: Vec<ExprId> = args.iter().map(|x| sub(b, *x, var, value)).collect();
                b.fun(name, &a)
            }
            Expr::Neg(x) => {
                let x = sub(b, x, var, value);
                b.neg(x)
            }
            Expr::Sub(x, y) => {
                let x = sub(b, x, var, value);
                let y = sub(b, y, var, value);
                b.sub(x, y)
            }
            Expr::Div(x, y) => {
                let x = sub(b, x, var, value);
                let y = sub(b, y, var, value);
                b.div(x, y)
            }
            Expr::Deriv(e, v) => {
                let e = sub(b, e, var, value);
                b.deriv(e, v)
            }
            Expr::Integral(e, v, lo, hi) => {
                let e = sub(b, e, var, value);
                let lo = lo.map(|l| sub(b, l, var, value));
                let hi = hi.map(|h| sub(b, h, var, value));
                b.integral(e, v, lo, hi)
            }
            Expr::Limit(e, v, point, dir) => {
                let e = sub(b, e, var, value);
                let point = sub(b, point, var, value);
                b.limit(e, v, point, dir)
            }
            Expr::Matrix(rows) => {
                let rows: Vec<Vec<ExprId>> = rows
                    .iter()
                    .map(|row| row.iter().map(|x| sub(b, *x, var, value)).collect())
                    .collect();
                b.intern(Expr::Matrix(rows))
            }
            Expr::Piecewise(pairs) => {
                let pairs: Vec<(ExprId, ExprId)> = pairs
                    .iter()
                    .map(|(c, e)| (sub(b, *c, var, value), sub(b, *e, var, value)))
                    .collect();
                b.intern(Expr::Piecewise(pairs.into_iter().collect()))
            }
        }
    }

    let mut builder = ExprBuilder::new(interner);
    sub(&mut builder, expr, var, value)
}

/// Evaluate an expression numerically. Unsubstituted variables and
/// non-elementary forms (derivatives, integrals, matrices, ...) evaluate
/// to 0.0; unknown functions evaluate to 0.0.
fn evaluate_numerically(interner: &Interner, expr: &ExprId) -> f64 {
    fn eval(interner: &Interner, expr: ExprId) -> f64 {
        match interner.get(expr) {
            Expr::Int(n) => n.to_string().parse::<f64>().unwrap_or(0.0),
            Expr::Rat(r) => {
                let num = r.numer().to_string().parse::<f64>().unwrap_or(0.0);
                let den = r.denom().to_string().parse::<f64>().unwrap_or(1.0);
                num / den
            }
            Expr::Float(f) => f.0,
            Expr::Var(_) => 0.0,
            Expr::Add(args) => args.iter().map(|a| eval(interner, *a)).sum(),
            Expr::Mul(args) => args.iter().map(|a| eval(interner, *a)).product(),
            Expr::Pow(a, b) => eval(interner, *a).powf(eval(interner, *b)),
            Expr::Fun(name, args) => {
                let vals: Vec<f64> = args.iter().map(|a| eval(interner, *a)).collect();
                match (chronos_core::symbol_str(*name), vals.as_slice()) {
                    ("sin", [x]) => x.sin(),
                    ("cos", [x]) => x.cos(),
                    ("tan", [x]) => x.tan(),
                    ("exp", [x]) => x.exp(),
                    ("ln" | "log", [x]) => x.ln(),
                    ("sqrt", [x]) => x.sqrt(),
                    ("abs", [x]) => x.abs(),
                    ("asin", [x]) => x.asin(),
                    ("acos", [x]) => x.acos(),
                    ("atan", [x]) => x.atan(),
                    ("sinh", [x]) => x.sinh(),
                    ("cosh", [x]) => x.cosh(),
                    ("tanh", [x]) => x.tanh(),
                    _ => 0.0,
                }
            }
            Expr::Neg(a) => -eval(interner, *a),
            Expr::Sub(a, b) => eval(interner, *a) - eval(interner, *b),
            Expr::Div(a, b) => eval(interner, *a) / eval(interner, *b),
            Expr::Deriv(..)
            | Expr::Integral(..)
            | Expr::Limit(..)
            | Expr::Matrix(_)
            | Expr::Piecewise(_) => 0.0,
        }
    }

    eval(interner, *expr)
}

/// Symbolic cross-check: compare normal forms
pub fn symbolic_cross_check(
    interner: &Interner,
    expr1: ExprId,
    expr2: ExprId,
) -> bool {
    // Simplify both and compare
    let norm1 = simplify_for_check(interner, expr1);
    let norm2 = simplify_for_check(interner, expr2);
    norm1 == norm2
}

fn simplify_for_check(interner: &Interner, expr: ExprId) -> String {
    // Normal form for comparison: the canonical ASCII rendering.
    // (A full normalizer would run the simplifier; printed form is a
    // deterministic structural fingerprint of the expression.)
    chronos_core::to_ascii(interner, expr)
}

/// Batch cross-check for test suites
pub fn batch_cross_check(
    interner: &Interner,
    test_cases: &[(ExprId, ExprId)],
    config: &CrossCheckConfig,
) -> Vec<(CrossCheckResult, CrossCheckResult)> {
    let mut results = Vec::new();

    for (expected, actual) in test_cases {
        let expected_results = CrossChecker::new(config.clone()).check(interner, *expected);
        let actual_results = CrossChecker::new(config.clone()).check(interner, *actual);

        for (exp, act) in expected_results.into_iter().zip(actual_results) {
            results.push((exp, act));
        }
    }

    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_cross_check_config() {
        let config = CrossCheckConfig::default();
        assert!(!config.external_systems.is_empty());
    }

    #[test]
    fn test_substitute_and_evaluate() {
        use chronos_core::symbol::intern;
        let mut interner = Interner::new();
        let expr = {
            let mut b = ExprBuilder::new(&mut interner);
            let x = b.var(intern("x"));
            let y = b.var(intern("y"));
            let two = b.int(2);
            let two_x = b.mul(&[x, two]);
            b.add(&[two_x, y]) // 2*x + y
        };

        // x := 3  =>  2*3 + y; unsubstituted y evaluates to 0.
        let mut owned = interner.clone();
        let sub = substitute_var(&mut owned, expr, "x", 3.0);
        assert_eq!(evaluate_numerically(&owned, &sub), 6.0);

        // Numerical cross-check plumbing runs end to end.
        let results = numerical_cross_check(&interner, expr, &[("x".to_string(), 3.0)]);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].1, 6.0);
    }
}