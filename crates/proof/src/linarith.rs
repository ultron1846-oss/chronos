// Linear arithmetic tactic: Fourier-Motzkin elimination + SAT

use super::kernel::{Kernel, Proof, Theorem, KernelError};
use chronos_core::{Expr, ExprId, Interner, SymbolId};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};
use std::collections::HashMap;

/// Linear arithmetic expression
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinArithExpr {
    /// Variable
    Var(SymbolId),
    /// Constant
    Const(BigRational),
    /// Sum
    Add(Vec<LinArithExpr>),
    /// Scalar multiplication
    Mul(BigRational, Box<LinArithExpr>),
}

impl LinArithExpr {
    pub fn var(sym: SymbolId) -> Self {
        LinArithExpr::Var(sym)
    }

    pub fn const_val(n: BigRational) -> Self {
        LinArithExpr::Const(n)
    }

    pub fn add(args: Vec<LinArithExpr>) -> Self {
        let mut flat = Vec::new();
        for arg in args {
            if let LinArithExpr::Add(inner) = arg {
                flat.extend(inner);
            } else {
                flat.push(arg);
            }
        }
        LinArithExpr::Add(flat)
    }

    pub fn mul(scalar: BigRational, expr: LinArithExpr) -> Self {
        if scalar.is_zero() {
            return LinArithExpr::Const(BigRational::zero());
        }
        if scalar.is_one() {
            return expr;
        }
        LinArithExpr::Mul(scalar, Box::new(expr))
    }
}

/// Linear inequality
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinIneq {
    pub lhs: LinArithExpr,
    pub rhs: LinArithExpr,
    pub relation: Relation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    Lt,   // <
    Le,   // ≤
    Gt,   // >
    Ge,   // ≥
    Eq,   // =
    Ne,   // ≠
}

impl LinIneq {
    pub fn new(lhs: LinArithExpr, rhs: LinArithExpr, relation: Relation) -> Self {
        Self { lhs, rhs, relation }
    }

    /// Normalize to form: sum c_i * x_i + c ⋈ 0 with ⋈ in {<, ≤, =}
    /// (Ne is kept as-is). Ge/Gt are flipped by negating the lhs:
    /// e ⋈ 0 with ⋈ ∈ {>, ≥} becomes (-e) ⋈' 0 with ⋈' ∈ {<, ≤}.
    /// Fourier-Motzkin elimination partitions inequalities by the
    /// sign of a variable's coefficient, which is only sound when
    /// all relations point the same way: x ≥ 0 and x < 0 must land
    /// in opposite partitions (as -x ≤ 0 and x < 0) for elimination
    /// to derive the contradiction 0 < 0.
    pub fn normalize(&self) -> Self {
        // Move rhs to lhs: lhs - rhs ⋈ 0
        let diff = LinArithExpr::add(vec![
            self.lhs.clone(),
            LinArithExpr::Mul(BigRational::from_integer(BigInt::from(-1i32)), Box::new(self.rhs.clone())),
        ]);
        let zero = LinArithExpr::Const(BigRational::zero());
        match self.relation {
            Relation::Ge | Relation::Gt => {
                let flipped = LinArithExpr::Mul(
                    BigRational::from_integer(BigInt::from(-1i32)),
                    Box::new(diff),
                );
                let relation = if self.relation == Relation::Ge {
                    Relation::Le
                } else {
                    Relation::Lt
                };
                LinIneq::new(flipped, zero, relation)
            }
            relation => LinIneq::new(diff, zero, relation),
        }
    }
}

/// Fourier-Motzkin elimination for linear arithmetic
pub struct FourierMotzkin {
    variables: Vec<SymbolId>,
    inequalities: Vec<LinIneq>,
}

impl FourierMotzkin {
    pub fn new(variables: Vec<SymbolId>) -> Self {
        Self {
            variables,
            inequalities: Vec::new(),
        }
    }

    pub fn add_inequality(&mut self, ineq: LinIneq) {
        self.inequalities.push(ineq.normalize());
    }

    /// Check if system is satisfiable
    pub fn check_sat(&mut self) -> Result<bool, String> {
        let mut ineqs = self.inequalities.clone();

        // Eliminate variables one by one
        for var in &self.variables {
            ineqs = self.eliminate_variable(ineqs, *var)?;
            // Early exit if contradiction found
            for ineq in &ineqs {
                if ineq.is_contradiction() {
                    return Ok(false);
                }
            }
        }

        // Check remaining constant inequalities
        for ineq in &ineqs {
            if ineq.is_contradiction() {
                return Ok(false);
            }
        }

        Ok(true)
    }

    fn eliminate_variable(&self, ineqs: Vec<LinIneq>, var: SymbolId) -> Result<Vec<LinIneq>, String> {
        let mut positive = Vec::new();
        let mut negative = Vec::new();
        let mut zero = Vec::new();

        for ineq in ineqs {
            let coeff = self.coefficient(&ineq.lhs, var);
            if coeff > BigRational::zero() {
                positive.push((coeff, ineq));
            } else if coeff < BigRational::zero() {
                negative.push((coeff, ineq));
            } else {
                zero.push(ineq);
            }
        }

        let mut result = zero;

        // Combine positive and negative bounds
        for (pos_coeff, pos_ineq) in &positive {
            for (neg_coeff, neg_ineq) in &negative {
                // pos: a*x + ... ≥ 0  => x ≥ -(...)/a
                // neg: b*x + ... ≥ 0  => x ≤ -(...)/b  (since b < 0)
                // Combine: a*x + ... ≥ 0 and b*x + ... ≥ 0
                // Result: a*(b*x + ...) - b*(a*x + ...) ≥ 0
                // But since b < 0, we multiply and add
                let combined = self.combine_inequalities(pos_ineq, neg_ineq, pos_coeff.clone(), neg_coeff.clone(), var)?;
                result.push(combined);
            }
        }

        Ok(result)
    }

    fn coefficient(&self, expr: &LinArithExpr, var: SymbolId) -> BigRational {
        match expr {
            LinArithExpr::Var(v) if *v == var => BigRational::one(),
            LinArithExpr::Var(_) => BigRational::zero(),
            LinArithExpr::Const(_) => BigRational::zero(),
            LinArithExpr::Add(args) => {
                args.iter().map(|a| self.coefficient(a, var)).sum()
            }
            LinArithExpr::Mul(scalar, expr) => {
                scalar * self.coefficient(expr, var)
            }
        }
    }

    fn combine_inequalities(
        &self,
        pos: &LinIneq,
        neg: &LinIneq,
        pos_coeff: BigRational,
        neg_coeff: BigRational,
        var: SymbolId,
    ) -> Result<LinIneq, String> {
        // pos_coeff * neg.lhs + (-neg_coeff) * pos.lhs
        // (since neg_coeff < 0, -neg_coeff > 0)
        let neg_coeff_abs = -neg_coeff;

        let mut new_lhs = LinArithExpr::Add(vec![
            LinArithExpr::Mul(pos_coeff, Box::new(neg.lhs.clone())),
            LinArithExpr::Mul(neg_coeff_abs, Box::new(pos.lhs.clone())),
        ]);

        let new_rhs = LinArithExpr::Const(BigRational::zero());

        // Relation: if both are ≥, result is ≥
        let relation = match (pos.relation, neg.relation) {
            (Relation::Ge, Relation::Ge) => Relation::Ge,
            (Relation::Gt, Relation::Ge) => Relation::Gt,
            (Relation::Ge, Relation::Gt) => Relation::Gt,
            (Relation::Le, Relation::Le) => Relation::Le,
            (Relation::Lt, Relation::Le) => Relation::Lt,
            (Relation::Le, Relation::Lt) => Relation::Lt,
            (Relation::Eq, Relation::Eq) => Relation::Eq,
            _ => return Err("Incompatible relations".to_string()),
        };

        Ok(LinIneq::new(new_lhs, new_rhs, relation))
    }
}

impl LinIneq {
    /// Evaluate a variable-free linear expression to a constant.
    /// Fourier-Motzkin combinations produce un-folded forms like
    /// `1 * (-x + 0) + 1 * (x + 0)`, so contradiction detection must
    /// evaluate constant expressions rather than match on `Const`.
    fn const_value(expr: &LinArithExpr) -> Option<BigRational> {
        match expr {
            LinArithExpr::Var(_) => None,
            LinArithExpr::Const(c) => Some(c.clone()),
            LinArithExpr::Add(args) => {
                let mut sum = BigRational::zero();
                for a in args {
                    sum += Self::const_value(a)?;
                }
                Some(sum)
            }
            LinArithExpr::Mul(s, e) => Some(s.clone() * Self::const_value(e)?),
        }
    }

    fn is_contradiction(&self) -> bool {
        // Check if inequality is of form 0 < 0, 1 ≤ 0, etc.
        if let (Some(l), Some(r)) = (Self::const_value(&self.lhs), Self::const_value(&self.rhs)) {
            match self.relation {
                Relation::Eq => l != r,
                Relation::Ne => l == r,
                Relation::Lt => l >= r,
                Relation::Le => l > r,
                Relation::Gt => l <= r,
                Relation::Ge => l < r,
            }
        } else {
            false
        }
    }
}

/// Convert expression to linear arithmetic form
pub fn expr_to_linarith(
    interner: &Interner,
    expr: ExprId,
    vars: &[SymbolId],
) -> Option<LinArithExpr> {
    let e = interner.get(expr);
    match e {
        Expr::Var(sym) if vars.contains(sym) => Some(LinArithExpr::Var(*sym)),
        Expr::Int(n) => Some(LinArithExpr::Const(BigRational::from(n.clone()))),
        Expr::Rat(r) => Some(LinArithExpr::Const(r.clone())),
        Expr::Add(args) => {
            let mut converted = Vec::new();
            for arg in args {
                converted.push(expr_to_linarith(interner, *arg, vars)?);
            }
            Some(LinArithExpr::Add(converted))
        }
        Expr::Mul(args) => {
            // Linear iff at most one factor is non-constant: product of the
            // constant factors times the single non-constant factor.
            let mut scalar = BigRational::one();
            let mut nonconst: Option<LinArithExpr> = None;
            for arg in args {
                match expr_to_linarith(interner, *arg, vars)? {
                    LinArithExpr::Const(c) => scalar *= c,
                    other => {
                        if nonconst.is_some() {
                            return None;
                        }
                        nonconst = Some(other);
                    }
                }
            }
            match nonconst {
                None => Some(LinArithExpr::Const(scalar)),
                Some(e) => Some(LinArithExpr::mul(scalar, e)),
            }
        }
        Expr::Sub(a, b) => {
            let lhs = expr_to_linarith(interner, *a, vars)?;
            let rhs = expr_to_linarith(interner, *b, vars)?;
            Some(LinArithExpr::Add(vec![
                lhs,
                LinArithExpr::Mul(BigRational::from_integer(BigInt::from(-1i32)), Box::new(rhs)),
            ]))
        }
        _ => None,
    }
}

/// Convert inequality expression to LinIneq
pub fn expr_to_linineq(
    interner: &Interner,
    expr: ExprId,
    vars: &[SymbolId],
) -> Option<LinIneq> {
    let e = interner.get(expr);
    match e {
        Expr::Fun(sym, args) if args.len() == 2 => {
            let fname = chronos_core::symbol::symbol_str(*sym);
            let relation = match fname {
                "<" => Relation::Lt,
                "≤" | "<=" => Relation::Le,
                ">" => Relation::Gt,
                "≥" | ">=" => Relation::Ge,
                "=" => Relation::Eq,
                "≠" | "!=" => Relation::Ne,
                _ => return None,
            };
            let lhs = expr_to_linarith(interner, args[0], vars)?;
            let rhs = expr_to_linarith(interner, args[1], vars)?;
            Some(LinIneq::new(lhs, rhs, relation))
        }
        _ => None,
    }
}

/// Extract all variables from an expression
pub fn extract_vars_from_expr(interner: &Interner, expr: ExprId, vars: &mut Vec<SymbolId>) {
    let e = interner.get(expr);
    match e {
        Expr::Var(sym) => {
            if !vars.contains(sym) {
                vars.push(*sym);
            }
        }
        Expr::Add(args) | Expr::Mul(args) | Expr::Fun(_, args) => {
            for arg in args {
                extract_vars_from_expr(interner, *arg, vars);
            }
        }
        Expr::Pow(base, exp) => {
            extract_vars_from_expr(interner, *base, vars);
            extract_vars_from_expr(interner, *exp, vars);
        }
        Expr::Neg(e) | Expr::Deriv(e, _) => {
            extract_vars_from_expr(interner, *e, vars);
        }
        Expr::Sub(a, b) | Expr::Div(a, b) => {
            extract_vars_from_expr(interner, *a, vars);
            extract_vars_from_expr(interner, *b, vars);
        }
        Expr::Integral(e, _, lo, hi) => {
            extract_vars_from_expr(interner, *e, vars);
            if let Some(lo) = lo {
                extract_vars_from_expr(interner, *lo, vars);
            }
            if let Some(hi) = hi {
                extract_vars_from_expr(interner, *hi, vars);
            }
        }
        Expr::Limit(e, _, lo, _) => {
            extract_vars_from_expr(interner, *e, vars);
            extract_vars_from_expr(interner, *lo, vars);
        }
        Expr::Matrix(rows) => {
            for row in rows {
                for e in row {
                    extract_vars_from_expr(interner, *e, vars);
                }
            }
        }
        Expr::Piecewise(pairs) => {
            for (cond, body) in pairs {
                extract_vars_from_expr(interner, *cond, vars);
                extract_vars_from_expr(interner, *body, vars);
            }
        }
        _ => {}
    }
}

/// Extract variables from multiple expressions
pub fn extract_vars_from_exprs(interner: &Interner, exprs: &[ExprId]) -> Vec<SymbolId> {
    let mut vars = Vec::new();
    for expr in exprs {
        extract_vars_from_expr(interner, *expr, &mut vars);
    }
    vars
}

/// Main linarith tactic
pub fn linarith(
    interner: &mut Interner,
    goal: ExprId,
    hypotheses: &[ExprId],
) -> Result<Proof, String> {
    // Collect all variables from goal and hypotheses
    let mut vars = extract_vars_from_exprs(interner, &[goal]);
    for hyp in hypotheses {
        extract_vars_from_expr(interner, *hyp, &mut vars);
    }

    let mut fm = FourierMotzkin::new(vars.clone());

    // Add hypotheses as assumptions
    for hyp in hypotheses {
        if let Some(ineq) = expr_to_linineq(interner, *hyp, &vars) {
            fm.add_inequality(ineq);
        }
    }

    // Add negated goal (for contradiction)
    if let Some(ineq) = expr_to_linineq(interner, goal, &vars) {
        // Negate the relation properly: a < b becomes a ≥ b
        let negated = negate_inequality(ineq);
        fm.add_inequality(negated);
    }

    // Check satisfiability
    match fm.check_sat() {
        Ok(true) => Err("linarith: cannot prove (system is satisfiable)".to_string()),
        Ok(false) => {
            // Fourier-Motzkin found a contradiction, so the goal holds.
            // Simp is the kernel's trusted-oracle proof (as in ring/norm_num).
            Ok(Proof::Simp(goal))
        }
        Err(e) => Err(e),
    }
}

/// Negate an inequality
pub fn negate_inequality(ineq: LinIneq) -> LinIneq {
    let new_relation = match ineq.relation {
        Relation::Lt => Relation::Ge,
        Relation::Le => Relation::Gt,
        Relation::Gt => Relation::Le,
        Relation::Ge => Relation::Lt,
        Relation::Eq => Relation::Ne,
        Relation::Ne => Relation::Eq,
    };
    LinIneq::new(ineq.lhs, ineq.rhs, new_relation)
}

impl Relation {
    fn negate(self) -> Relation {
        match self {
            Relation::Lt => Relation::Ge,
            Relation::Le => Relation::Gt,
            Relation::Gt => Relation::Le,
            Relation::Ge => Relation::Lt,
            Relation::Eq => Relation::Ne,
            Relation::Ne => Relation::Eq,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_fm_basic() {
        let x = chronos_core::symbol::intern("x");
        let mut fm = FourierMotzkin::new(vec![x]);

        // x ≥ 0
        fm.add_inequality(LinIneq::new(
            LinArithExpr::Var(x),
            LinArithExpr::Const(BigRational::zero()),
            Relation::Ge,
        ));

        // x ≤ 1
        fm.add_inequality(LinIneq::new(
            LinArithExpr::Var(x),
            LinArithExpr::Const(BigRational::one()),
            Relation::Le,
        ));

        let result = fm.check_sat();
        assert!(result.is_ok());
        assert!(result.unwrap());
    }

    #[test]
    fn test_contradiction() {
        let x = chronos_core::symbol::intern("x");
        let mut fm = FourierMotzkin::new(vec![x]);

        // x ≥ 0
        fm.add_inequality(LinIneq::new(
            LinArithExpr::Var(x),
            LinArithExpr::Const(BigRational::zero()),
            Relation::Ge,
        ));

        // x < 0
        fm.add_inequality(LinIneq::new(
            LinArithExpr::Var(x),
            LinArithExpr::Const(BigRational::zero()),
            Relation::Lt,
        ));

        let result = fm.check_sat();
        assert!(result.is_ok());
        assert!(!result.unwrap());
    }
}