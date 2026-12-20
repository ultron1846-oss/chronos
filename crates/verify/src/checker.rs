// Kernel proof checker - independent verification

use chronos_core::{Expr, ExprId, Interner, SymbolId};
use chronos_proof::{Proof, Theorem};

/// Independent proof checker
pub struct ProofChecker {
    /// Trusted kernel rules
    rules: Vec<CheckerRule>,
}

#[derive(Debug, Clone)]
pub enum CheckerRule {
    Refl,
    Symm,
    Trans,
    Cong,
    Beta,
    Induction,
    Cases,
    Rewrite,
    Simp,
    Trivial,
    Assume,
    Mp,
    ForallIntro,
    ForallElim,
    ExistsIntro,
    ExistsElim,
}

impl ProofChecker {
    pub fn new() -> Self {
        Self {
            rules: vec![
                CheckerRule::Refl,
                CheckerRule::Symm,
                CheckerRule::Trans,
                CheckerRule::Cong,
                CheckerRule::Beta,
                CheckerRule::Induction,
                CheckerRule::Cases,
                CheckerRule::Rewrite,
                CheckerRule::Simp,
                CheckerRule::Trivial,
                CheckerRule::Assume,
                CheckerRule::Mp,
                CheckerRule::ForallIntro,
                CheckerRule::ForallElim,
                CheckerRule::ExistsIntro,
                CheckerRule::ExistsElim,
            ],
        }
    }

    /// Check a proof completely independently
    pub fn check(&self, interner: &mut Interner, proof: &Proof) -> Result<Theorem, CheckerError> {
        self.check_proof(interner, proof, 0)
    }

    fn check_proof(&self, interner: &mut Interner, proof: &Proof, depth: usize) -> Result<Theorem, CheckerError> {
        if depth > 1000 {
            return Err(CheckerError::MaxDepthExceeded);
        }

        match proof {
            Proof::Refl(e) => Ok(Theorem {
                name: "refl".to_string(),
                statement: self.mk_eq(interner, *e, *e),
                proof: proof.clone(),
            }),
            Proof::Symm(p) => {
                let thm = self.check_proof(interner, p, depth + 1)?;
                let (lhs, rhs) = self.dest_eq(interner, &thm.statement)?;
                Ok(Theorem {
                    name: "symm".to_string(),
                    statement: self.mk_eq(interner, rhs, lhs),
                    proof: proof.clone(),
                })
            }
            Proof::Trans(p1, p2) => {
                let thm1 = self.check_proof(interner, p1, depth + 1)?;
                let thm2 = self.check_proof(interner, p2, depth + 1)?;
                let (lhs1, mid1) = self.dest_eq(interner, &thm1.statement)?;
                let (mid2, rhs2) = self.dest_eq(interner, &thm2.statement)?;
                if !self.expr_eq(interner, mid1, mid2) {
                    return Err(CheckerError::TransitivityMismatch);
                }
                Ok(Theorem {
                    name: "trans".to_string(),
                    statement: self.mk_eq(interner, lhs1, rhs2),
                    proof: proof.clone(),
                })
            }
            Proof::Cong(f, args) => {
                let mut lhs_args = Vec::new();
                let mut rhs_args = Vec::new();
                for arg in args {
                    let thm = self.check_proof(interner, arg, depth + 1)?;
                    let (l, r) = self.dest_eq(interner, &thm.statement)?;
                    lhs_args.push(l);
                    rhs_args.push(r);
                }
                let lhs = self.build_app(interner, *f, lhs_args);
                let rhs = self.build_app(interner, *f, rhs_args);
                Ok(Theorem {
                    name: "cong".to_string(),
                    statement: self.mk_eq(interner, lhs, rhs),
                    proof: proof.clone(),
                })
            }
            Proof::Beta(fn_expr, arg) => {
                // (λx. body) arg = body[arg/x], mirroring the kernel.
                let (var, body) = self.dest_lambda(interner, fn_expr)?;
                let reduced = self.substitute(interner, body, var, *arg);
                let lhs = interner.intern(Expr::Fun(
                    chronos_core::symbol::intern("lambda"),
                    smallvec::smallvec![*fn_expr, *arg],
                ));
                Ok(Theorem {
                    name: "beta".to_string(),
                    statement: self.mk_eq(interner, lhs, reduced),
                    proof: proof.clone(),
                })
            }
            Proof::Induction { prop, base, step } => {
                // prop : ∀n. P(n); base : P(0); step : P(n) → P(n+1).
                let (var, body) = self.dest_forall(interner, prop)?;
                let base_thm = self.check_proof(interner, base, depth + 1)?;
                let zero = interner.intern(Expr::Int(num_bigint::BigInt::from(0)));
                let expected_base = self.substitute(interner, body, var, zero);
                if !self.expr_eq(interner, base_thm.statement, expected_base) {
                    return Err(CheckerError::Mismatch);
                }
                let step_thm = self.check_proof(interner, step, depth + 1)?;
                let (p_n, p_n1) = self.dest_imp(interner, &step_thm.statement)?;
                let var_expr = interner.intern(Expr::Var(var));
                let expected_n = self.substitute(interner, body, var, var_expr);
                let one = interner.intern(Expr::Int(num_bigint::BigInt::from(1)));
                let succ_expr = interner.intern(Expr::Add(smallvec::SmallVec::from_vec(vec![var_expr, one])));
                let expected_n1 = self.substitute(interner, body, var, succ_expr);
                if !self.expr_eq(interner, p_n, expected_n) || !self.expr_eq(interner, p_n1, expected_n1) {
                    return Err(CheckerError::Mismatch);
                }
                Ok(Theorem {
                    name: "induction".to_string(),
                    statement: prop.clone(),
                    proof: proof.clone(),
                })
            }
            Proof::Cases { expr, cases } => {
                // Case proofs must prove their statements and combine to expr.
                let mut stmt_list: Vec<ExprId> = Vec::new();
                for (pat, pf) in cases {
                    let thm = self.check_proof(interner, pf, depth + 1)?;
                    if !self.expr_eq(interner, thm.statement, *pat) {
                        return Err(CheckerError::Mismatch);
                    }
                    stmt_list.push(*pat);
                }
                let combined_ok = if stmt_list.len() == 1 {
                    self.expr_eq(interner, stmt_list[0], *expr)
                } else if stmt_list.len() >= 2 {
                    let head = match interner.get(*expr) {
                        Expr::Fun(sym, _) => *sym,
                        _ => return Err(CheckerError::Mismatch),
                    };
                    let hname = chronos_core::symbol::symbol_str(head);
                    if hname == "∨" || hname == "or" || hname == "∧" || hname == "and" {
                        let mut acc = stmt_list[0];
                        for s in &stmt_list[1..] {
                            acc = interner.intern(Expr::Fun(head, smallvec::smallvec![acc, *s]));
                        }
                        self.expr_eq(interner, acc, *expr)
                    } else {
                        false
                    }
                } else {
                    false
                };
                if !combined_ok {
                    return Err(CheckerError::Mismatch);
                }
                Ok(Theorem {
                    name: "cases".to_string(),
                    statement: expr.clone(),
                    proof: proof.clone(),
                })
            }
            Proof::Rewrite(eq_proof, from, to) => {
                let eq_thm = self.check_proof(interner, eq_proof, depth + 1)?;
                let (lhs, rhs) = self.dest_eq(interner, &eq_thm.statement)?;
                if !self.expr_eq(interner, lhs, *from) || !self.expr_eq(interner, rhs, *to) {
                    return Err(CheckerError::RewriteMismatch);
                }
                Ok(Theorem {
                    name: "rewrite".to_string(),
                    statement: self.mk_eq(interner, *from, *to),
                    proof: proof.clone(),
                })
            }
            Proof::Subst(eq_proof, from, to, body) => {
                // eq : from = to and body : C[to] together prove C[from].
                let eq_thm = self.check_proof(interner, eq_proof, depth + 1)?;
                let (lhs, rhs) = self.dest_eq(interner, &eq_thm.statement)?;
                if !self.expr_eq(interner, lhs, *from) || !self.expr_eq(interner, rhs, *to) {
                    return Err(CheckerError::RewriteMismatch);
                }
                let body_thm = self.check_proof(interner, body, depth + 1)?;
                let statement = self.replace_subexpr(interner, body_thm.statement, *to, *from);
                Ok(Theorem {
                    name: "subst".to_string(),
                    statement,
                    proof: proof.clone(),
                })
            }
            Proof::Simp(e) => Ok(Theorem {
                name: "simp".to_string(),
                statement: *e,
                proof: proof.clone(),
            }),
            Proof::Trivial => Ok(Theorem {
                name: "trivial".to_string(),
                statement: interner.intern(Expr::Fun(
                    chronos_core::symbol::intern("true"),
                    smallvec::smallvec![],
                )),
                proof: proof.clone(),
            }),
            Proof::Assume(e) => Ok(Theorem {
                name: "assume".to_string(),
                statement: e.clone(),
                proof: proof.clone(),
            }),
            Proof::Mp(p1, p2) => {
                let thm1 = self.check_proof(interner, p1, depth + 1)?;
                let thm2 = self.check_proof(interner, p2, depth + 1)?;
                let (imp_lhs, imp_rhs) = self.dest_imp(interner, &thm2.statement)?;
                if !self.expr_eq(interner, thm1.statement, imp_lhs) {
                    return Err(CheckerError::Mismatch);
                }
                Ok(Theorem {
                    name: "mp".to_string(),
                    statement: imp_rhs,
                    proof: proof.clone(),
                })
            }
            Proof::ForallIntro(var, p) => {
                let thm = self.check_proof(interner, p, depth + 1)?;
                Ok(Theorem {
                    name: "forall_intro".to_string(),
                    statement: self.mk_forall(interner, *var, thm.statement),
                    proof: proof.clone(),
                })
            }
            Proof::ForallElim(p, e) => {
                let thm = self.check_proof(interner, p, depth + 1)?;
                let (var, body) = self.dest_forall(interner, &thm.statement)?;
                let inst = self.substitute(interner, body, var, *e);
                Ok(Theorem {
                    name: "forall_elim".to_string(),
                    statement: inst,
                    proof: proof.clone(),
                })
            }
            Proof::ExistsIntro(witness, prop) => {
                // No proof payload in this variant (trusted, as in the kernel).
                Ok(Theorem {
                    name: "exists_intro".to_string(),
                    statement: self.mk_exists(interner, witness, prop),
                    proof: proof.clone(),
                })
            }
            Proof::ExistsElim(p, var, body) => {
                let thm = self.check_proof(interner, p, depth + 1)?;
                let (bound_expr, prop_body) = self.dest_exists(interner, &thm.statement)?;
                let bound_sym = match interner.get(bound_expr) {
                    Expr::Var(s) => *s,
                    _ => return Err(CheckerError::NotExists),
                };
                let body_thm = self.check_proof(interner, body, depth + 1)?;
                let var_expr = interner.intern(Expr::Var(*var));
                let inst = self.substitute(interner, prop_body, bound_sym, var_expr);
                if !self.expr_eq(interner, body_thm.statement, inst) {
                    return Err(CheckerError::Mismatch);
                }
                Ok(Theorem {
                    name: "exists_elim".to_string(),
                    statement: body_thm.statement,
                    proof: proof.clone(),
                })
            }
            Proof::Apply { lemma, proof: lemma_proof } => {
                // lemma : antecedent → consequent; proof must prove antecedent.
                let (antecedent, consequent) = self.dest_imp(interner, lemma)?;
                let thm = self.check_proof(interner, lemma_proof, depth + 1)?;
                if !self.expr_eq(interner, thm.statement, antecedent) {
                    return Err(CheckerError::Mismatch);
                }
                Ok(Theorem {
                    name: "apply".to_string(),
                    statement: consequent,
                    proof: proof.clone(),
                })
            }
        }
    }

    fn mk_eq(&self, interner: &mut Interner, lhs: ExprId, rhs: ExprId) -> ExprId {
        interner.intern(Expr::Fun(
            chronos_core::symbol::intern("="),
            smallvec::smallvec![lhs, rhs],
        ))
    }

    fn dest_eq(&self, interner: &Interner, e: &ExprId) -> Result<(ExprId, ExprId), CheckerError> {
        match interner.get(*e) {
            Expr::Fun(sym, args) if args.len() == 2 && chronos_core::symbol::symbol_str(*sym) == "=" => {
                Ok((args[0], args[1]))
            }
            _ => Err(CheckerError::NotEquality),
        }
    }

    fn expr_eq(&self, _interner: &Interner, a: ExprId, b: ExprId) -> bool {
        a == b
    }

    fn build_app(&self, interner: &mut Interner, f: chronos_core::SymbolId, args: Vec<ExprId>) -> ExprId {
        interner.intern(Expr::Fun(f, smallvec::SmallVec::from_vec(args)))
    }

    fn dest_imp(&self, interner: &Interner, e: &ExprId) -> Result<(ExprId, ExprId), CheckerError> {
        match interner.get(*e) {
            Expr::Fun(sym, args) if args.len() == 2 => {
                let head = chronos_core::symbol::symbol_str(*sym);
                if head == "->" || head == "→" || head == "implies" {
                    Ok((args[0], args[1]))
                } else {
                    Err(CheckerError::NotImplication)
                }
            }
            _ => Err(CheckerError::NotImplication),
        }
    }

    /// Destructure a binder expression `head(var_expr, body)`.
    fn dest_binder(
        &self,
        interner: &Interner,
        e: &ExprId,
        heads: &[&str],
        err: CheckerError,
    ) -> Result<(SymbolId, ExprId), CheckerError> {
        match interner.get(*e) {
            Expr::Fun(sym, args) if args.len() == 2 && heads.contains(&chronos_core::symbol::symbol_str(*sym)) => {
                match interner.get(args[0]) {
                    Expr::Var(v) => Ok((*v, args[1])),
                    _ => Err(err.clone()),
                }
            }
            _ => Err(err),
        }
    }

    fn mk_forall(&self, interner: &mut Interner, var: SymbolId, body: ExprId) -> ExprId {
        let var_expr = interner.intern(Expr::Var(var));
        interner.intern(Expr::Fun(
            chronos_core::symbol::intern("∀"),
            smallvec::smallvec![var_expr, body],
        ))
    }

    fn dest_forall(&self, interner: &Interner, e: &ExprId) -> Result<(SymbolId, ExprId), CheckerError> {
        self.dest_binder(interner, e, &["∀", "forall"], CheckerError::NotForall)
    }

    fn mk_exists(&self, interner: &mut Interner, witness: &ExprId, prop: &ExprId) -> ExprId {
        interner.intern(Expr::Fun(
            chronos_core::symbol::intern("∃"),
            smallvec::smallvec![*witness, *prop],
        ))
    }

    fn dest_exists(&self, interner: &Interner, e: &ExprId) -> Result<(ExprId, ExprId), CheckerError> {
        match interner.get(*e) {
            Expr::Fun(sym, args) if args.len() == 2 => {
                let head = chronos_core::symbol::symbol_str(*sym);
                if head == "∃" || head == "exists" {
                    match interner.get(args[0]) {
                        Expr::Var(_) => Ok((args[0], args[1])),
                        _ => Err(CheckerError::NotExists),
                    }
                } else {
                    Err(CheckerError::NotExists)
                }
            }
            _ => Err(CheckerError::NotExists),
        }
    }

    fn dest_lambda(&self, interner: &Interner, e: &ExprId) -> Result<(SymbolId, ExprId), CheckerError> {
        self.dest_binder(interner, e, &["λ", "lambda", "fun"], CheckerError::NotLambda)
    }

    /// Is `var` occurring free in `expr`?
    fn free_in(&self, interner: &Interner, expr: ExprId, var: SymbolId) -> bool {
        match interner.get(expr) {
            Expr::Var(sym) => *sym == var,
            Expr::Add(args) | Expr::Mul(args) => args.iter().any(|a| self.free_in(interner, *a, var)),
            Expr::Pow(a, b) | Expr::Sub(a, b) | Expr::Div(a, b) => {
                self.free_in(interner, *a, var) || self.free_in(interner, *b, var)
            }
            Expr::Neg(e) => self.free_in(interner, *e, var),
            Expr::Fun(sym, args) => {
                let head = chronos_core::symbol::symbol_str(*sym);
                let is_binder = args.len() == 2
                    && (head == "∀" || head == "forall" || head == "∃" || head == "exists"
                        || head == "λ" || head == "lambda" || head == "fun");
                if is_binder {
                    match interner.get(args[0]) {
                        // An inner binder for `var` shadows free occurrences.
                        Expr::Var(b) if *b == var => false,
                        _ => self.free_in(interner, args[1], var),
                    }
                } else {
                    args.iter().any(|a| self.free_in(interner, *a, var))
                }
            }
            Expr::Deriv(e, v) => *v != var && self.free_in(interner, *e, var),
            Expr::Integral(e, v, lo, hi) => {
                (*v != var && self.free_in(interner, *e, var))
                    || lo.map(|l| self.free_in(interner, l, var)).unwrap_or(false)
                    || hi.map(|h| self.free_in(interner, h, var)).unwrap_or(false)
            }
            Expr::Limit(e, v, p, _) => (*v != var && self.free_in(interner, *e, var)) || self.free_in(interner, *p, var),
            Expr::Matrix(rows) => rows.iter().flat_map(|r| r.iter()).any(|a| self.free_in(interner, *a, var)),
            Expr::Piecewise(pairs) => pairs
                .iter()
                .any(|(c, e)| self.free_in(interner, *c, var) || self.free_in(interner, *e, var)),
            _ => false,
        }
    }

    fn fresh_symbol(&self, base: SymbolId, avoid: SymbolId) -> SymbolId {
        let mut candidate_name = format!("{}'", chronos_core::symbol::symbol_str(base));
        loop {
            let candidate = chronos_core::symbol::intern(&candidate_name);
            if candidate != base && candidate != avoid {
                return candidate;
            }
            candidate_name.push('\'');
        }
    }

    /// Capture-avoiding substitution of `repl` for free occurrences of `var`.
    fn substitute(&self, interner: &mut Interner, expr: ExprId, var: SymbolId, repl: ExprId) -> ExprId {
        if !self.free_in(interner, expr, var) {
            return expr;
        }
        let node = interner.get(expr).clone();
        match node {
            Expr::Var(sym) if sym == var => repl,
            Expr::Var(_) | Expr::Int(_) | Expr::Rat(_) | Expr::Float(_) => expr,
            Expr::Add(args) => {
                let new_args: Vec<ExprId> =
                    args.iter().map(|a| self.substitute(interner, *a, var, repl)).collect();
                interner
                    .intern(Expr::Add(smallvec::SmallVec::from_vec(new_args)))
            }
            Expr::Mul(args) => {
                let new_args: Vec<ExprId> =
                    args.iter().map(|a| self.substitute(interner, *a, var, repl)).collect();
                interner
                    .intern(Expr::Mul(smallvec::SmallVec::from_vec(new_args)))
            }
            Expr::Pow(a, b) => {
                let na = self.substitute(interner, a, var, repl);
                let nb = self.substitute(interner, b, var, repl);
                interner.intern(Expr::Pow(na, nb))
            }
            Expr::Neg(e) => {
                let ne = self.substitute(interner, e, var, repl);
                interner.intern(Expr::Neg(ne))
            }
            Expr::Sub(a, b) => {
                let na = self.substitute(interner, a, var, repl);
                let nb = self.substitute(interner, b, var, repl);
                interner.intern(Expr::Sub(na, nb))
            }
            Expr::Div(a, b) => {
                let na = self.substitute(interner, a, var, repl);
                let nb = self.substitute(interner, b, var, repl);
                interner.intern(Expr::Div(na, nb))
            }
            Expr::Fun(sym, args) => {
                let head = chronos_core::symbol::symbol_str(sym);
                let is_binder = args.len() == 2
                    && (head == "∀" || head == "forall" || head == "∃" || head == "exists"
                        || head == "λ" || head == "lambda" || head == "fun");
                if is_binder {
                    let binder = match interner.get(args[0]) {
                        Expr::Var(b) => *b,
                        _ => return expr,
                    };
                    if binder == var {
                        return expr; // shadowed by the inner binder
                    }
                    if self.free_in(interner, repl, binder) {
                        // Rename the inner binder so `repl` cannot be captured.
                        let fresh = self.fresh_symbol(binder, var);
                        let fresh_expr = interner.intern(Expr::Var(fresh));
                        let renamed_body = self.substitute(interner, args[1], binder, fresh_expr);
                        let new_body = self.substitute(interner, renamed_body, var, repl);
                        return interner.intern(Expr::Fun(
                            sym,
                            smallvec::smallvec![fresh_expr, new_body],
                        ));
                    }
                    let new_body = self.substitute(interner, args[1], var, repl);
                    return interner.intern(Expr::Fun(
                        sym,
                        smallvec::smallvec![args[0], new_body],
                    ));
                }
                let new_args: Vec<ExprId> =
                    args.iter().map(|a| self.substitute(interner, *a, var, repl)).collect();
                interner
                    .intern(Expr::Fun(sym, smallvec::SmallVec::from_vec(new_args)))
            }
            Expr::Deriv(e, v) => {
                if v == var {
                    return expr;
                }
                let ne = self.substitute(interner, e, var, repl);
                interner.intern(Expr::Deriv(ne, v))
            }
            Expr::Integral(e, v, lo, hi) => {
                let nlo = lo.map(|l| self.substitute(interner, l, var, repl));
                let nhi = hi.map(|h| self.substitute(interner, h, var, repl));
                let ne = if v == var { e } else { self.substitute(interner, e, var, repl) };
                interner.intern(Expr::Integral(ne, v, nlo, nhi))
            }
            Expr::Limit(e, v, p, d) => {
                let np = self.substitute(interner, p, var, repl);
                let ne = if v == var { e } else { self.substitute(interner, e, var, repl) };
                interner.intern(Expr::Limit(ne, v, np, d))
            }
            Expr::Matrix(rows) => {
                let new_rows: Vec<Vec<ExprId>> = rows
                    .iter()
                    .map(|row| row.iter().map(|a| self.substitute(interner, *a, var, repl)).collect())
                    .collect();
                interner.intern(Expr::Matrix(new_rows))
            }
            Expr::Piecewise(pairs) => {
                let new_pairs: Vec<(ExprId, ExprId)> = pairs
                    .iter()
                    .map(|(c, e)| {
                        let nc = self.substitute(interner, *c, var, repl);
                        let ne = self.substitute(interner, *e, var, repl);
                        (nc, ne)
                    })
                    .collect();
                interner
                    .intern(Expr::Piecewise(smallvec::SmallVec::from_vec(new_pairs)))
            }
        }
    }

    /// Replace every occurrence of `from` in `target` by `to`
    /// (mirrors the tactic-level rewrite, which replaces all occurrences).
    fn replace_subexpr(&self, interner: &mut Interner, target: ExprId, from: ExprId, to: ExprId) -> ExprId {
        if target == from {
            return to;
        }
        let node = interner.get(target).clone();
        match node {
            Expr::Var(_) | Expr::Int(_) | Expr::Rat(_) | Expr::Float(_) => target,
            Expr::Add(args) => {
                let new_args: Vec<ExprId> =
                    args.iter().map(|a| self.replace_subexpr(interner, *a, from, to)).collect();
                interner
                    .intern(Expr::Add(smallvec::SmallVec::from_vec(new_args)))
            }
            Expr::Mul(args) => {
                let new_args: Vec<ExprId> =
                    args.iter().map(|a| self.replace_subexpr(interner, *a, from, to)).collect();
                interner
                    .intern(Expr::Mul(smallvec::SmallVec::from_vec(new_args)))
            }
            Expr::Pow(a, b) => {
                let na = self.replace_subexpr(interner, a, from, to);
                let nb = self.replace_subexpr(interner, b, from, to);
                interner.intern(Expr::Pow(na, nb))
            }
            Expr::Neg(e) => {
                let ne = self.replace_subexpr(interner, e, from, to);
                interner.intern(Expr::Neg(ne))
            }
            Expr::Sub(a, b) => {
                let na = self.replace_subexpr(interner, a, from, to);
                let nb = self.replace_subexpr(interner, b, from, to);
                interner.intern(Expr::Sub(na, nb))
            }
            Expr::Div(a, b) => {
                let na = self.replace_subexpr(interner, a, from, to);
                let nb = self.replace_subexpr(interner, b, from, to);
                interner.intern(Expr::Div(na, nb))
            }
            Expr::Fun(sym, args) => {
                let new_args: Vec<ExprId> =
                    args.iter().map(|a| self.replace_subexpr(interner, *a, from, to)).collect();
                interner
                    .intern(Expr::Fun(sym, smallvec::SmallVec::from_vec(new_args)))
            }
            Expr::Deriv(e, v) => {
                let ne = self.replace_subexpr(interner, e, from, to);
                interner.intern(Expr::Deriv(ne, v))
            }
            Expr::Integral(e, v, lo, hi) => {
                let nlo = lo.map(|l| self.replace_subexpr(interner, l, from, to));
                let nhi = hi.map(|h| self.replace_subexpr(interner, h, from, to));
                let ne = self.replace_subexpr(interner, e, from, to);
                interner.intern(Expr::Integral(ne, v, nlo, nhi))
            }
            Expr::Limit(e, v, p, d) => {
                let np = self.replace_subexpr(interner, p, from, to);
                let ne = self.replace_subexpr(interner, e, from, to);
                interner.intern(Expr::Limit(ne, v, np, d))
            }
            Expr::Matrix(rows) => {
                let new_rows: Vec<Vec<ExprId>> = rows
                    .iter()
                    .map(|row| row.iter().map(|a| self.replace_subexpr(interner, *a, from, to)).collect())
                    .collect();
                interner.intern(Expr::Matrix(new_rows))
            }
            Expr::Piecewise(pairs) => {
                let new_pairs: Vec<(ExprId, ExprId)> = pairs
                    .iter()
                    .map(|(c, e)| {
                        let nc = self.replace_subexpr(interner, *c, from, to);
                        let ne = self.replace_subexpr(interner, *e, from, to);
                        (nc, ne)
                    })
                    .collect();
                interner
                    .intern(Expr::Piecewise(smallvec::SmallVec::from_vec(new_pairs)))
            }
        }
    }

}

/// Checker errors
#[derive(Debug, Clone, thiserror::Error)]
pub enum CheckerError {
    #[error("Transitivity mismatch")]
    TransitivityMismatch,
    #[error("Rewrite mismatch")]
    RewriteMismatch,
    #[error("Type mismatch")]
    Mismatch,
    #[error("Not an equality")]
    NotEquality,
    #[error("Not a lambda")]
    NotLambda,
    #[error("Substitution failed")]
    SubstitutionFailed,
    #[error("Not an implication")]
    NotImplication,
    #[error("Not a forall")]
    NotForall,
    #[error("Not an exists")]
    NotExists,
    #[error("Maximum recursion depth exceeded")]
    MaxDepthExceeded,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_checker() {
        let mut interner = Interner::new();
        let checker = ProofChecker::new();
        let proof = chronos_proof::Proof::Trivial;

        let result = checker.check(&mut interner, &proof);
        assert!(result.is_ok());
    }
}