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
        // Both multipliers are positive (pos_coeff > 0, -neg_coeff > 0),
        // so strictness propagates: the sum is strict iff either side is.
        // Eq combined with any inequality yields that inequality.
        let relation = match (pos.relation, neg.relation) {
            (Relation::Ge, Relation::Ge) => Relation::Ge,
            (Relation::Gt, Relation::Ge) | (Relation::Ge, Relation::Gt) | (Relation::Gt, Relation::Gt) => Relation::Gt,
            (Relation::Le, Relation::Le) => Relation::Le,
            (Relation::Lt, Relation::Le) | (Relation::Le, Relation::Lt) | (Relation::Lt, Relation::Lt) => Relation::Lt,
            (Relation::Eq, Relation::Eq) => Relation::Eq,
            (Relation::Eq, r) | (r, Relation::Eq) => r,
            _ => return Err("Incompatible relations".to_string()),
        };

        Ok(LinIneq::new(new_lhs, new_rhs, relation))
    }
}

impl LinIneq {
    /// Collect a linear expression into (constant, [(var, coeff)]),
    /// merging duplicate variables. Fourier-Motzkin combinations
    /// leave un-folded forms like `1 * (-x + 0) + 1 * (x + 0)`, so
    /// contradiction detection must cancel variables algebraically
    /// rather than only recognizing literal `Const` sides.
    fn linear_form(expr: &LinArithExpr) -> (BigRational, Vec<(SymbolId, BigRational)>) {
        match expr {
            LinArithExpr::Var(v) => (BigRational::zero(), vec![(*v, BigRational::one())]),
            LinArithExpr::Const(c) => (c.clone(), Vec::new()),
            LinArithExpr::Add(args) => {
                let mut constant = BigRational::zero();
                let mut coeffs: Vec<(SymbolId, BigRational)> = Vec::new();
                for a in args {
                    let (c, cs) = Self::linear_form(a);
                    constant += c;
                    Self::merge_coeffs(&mut coeffs, cs);
                }
                (constant, coeffs)
            }
            LinArithExpr::Mul(s, e) => {
                let (c, cs) = Self::linear_form(e);
                let scaled = cs.into_iter().map(|(v, k)| (v, s.clone() * k)).collect();
                (s.clone() * c, scaled)
            }
        }
    }

    fn merge_coeffs(target: &mut Vec<(SymbolId, BigRational)>, src: Vec<(SymbolId, BigRational)>) {
        for (v, k) in src {
            if let Some(entry) = target.iter_mut().find(|(tv, _)| *tv == v) {
                entry.1 += k;
            } else {
                target.push((v, k));
            }
        }
    }

    fn is_contradiction(&self) -> bool {
        // Reduce lhs - rhs to a linear form; it is a contradiction
        // iff every variable coefficient cancels to zero and the
        // remaining constant inequality is false.
        let (lc, lcs) = Self::linear_form(&self.lhs);
        let (rc, rcs) = Self::linear_form(&self.rhs);
        let mut coeffs = lcs;
        Self::merge_coeffs(
            &mut coeffs,
            rcs.into_iter().map(|(v, k)| (v, -k)).collect(),
        );
        if coeffs.iter().any(|(_, k)| *k != BigRational::zero()) {
            return false;
        }
        let diff = lc - rc;
        match self.relation {
            Relation::Eq => diff != BigRational::zero(),
            Relation::Ne => diff == BigRational::zero(),
            Relation::Lt => diff >= BigRational::zero(),
            Relation::Le => diff > BigRational::zero(),
            Relation::Gt => diff <= BigRational::zero(),
            Relation::Ge => diff < BigRational::zero(),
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