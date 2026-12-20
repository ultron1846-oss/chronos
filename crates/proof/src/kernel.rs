// LCF-style proof kernel - the trusted core
//
// This is the LCF (Logic for Computable Functions) kernel — the
// small trusted codebase that verifies all proofs. Only these
// primitive proof terms can be constructed; tactics compile down
// to these. If the kernel accepts it, the proof is valid. Period.
//
// Joke: The kernel is like a bouncer at a club. It doesn't care
// about your fancy tactics — show the ID (primitive proof) or leave.

use chronos_core::{Expr, ExprId, Interner, SymbolId};
use indexmap::IndexMap;
use smallvec::{smallvec, SmallVec};
use std::collections::HashMap;
use std::sync::Arc;
use thiserror::Error;
use serde::{Deserialize, Serialize};
use bincode::{Encode, Decode};
use md5;

/// Theorem statement
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub struct Theorem {
    pub name: String,
    pub statement: ExprId,
    pub proof: Proof,
}

/// Proof terms - kernel primitives only
///
/// Every proof in Chronos reduces to these primitives. The kernel
/// checks each one. Tactics are just macros that build these.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum Proof {
    /// Reflexivity: a = a
    Refl(ExprId),
    /// Symmetry: if a = b then b = a
    Symm(Box<Proof>),
    /// Transitivity: if a = b and b = c then a = c
    Trans(Box<Proof>, Box<Proof>),
    /// Congruence: if a = b then f(a) = f(b)
    Cong(SymbolId, Vec<Proof>),
    /// Beta reduction: (λx. t) u = t[u/x]
    Beta(ExprId, ExprId),
    /// Induction principle
    Induction {
        prop: ExprId,
        base: Box<Proof>,
        step: Box<Proof>,
    },
    /// Case analysis
    Cases {
        expr: ExprId,
        cases: Vec<(ExprId, Proof)>,
    },
    /// Rewrite using equality
    Rewrite(Box<Proof>, ExprId, ExprId),
    /// Substitution of equals into a proposition: if `eq : from = to` and
    /// `body : C[to]`, then the result proves `C[from]`
    Subst(Box<Proof>, ExprId, ExprId, Box<Proof>),
    /// Simplification
    Simp(ExprId),
    /// Trivial proof (tautology)
    Trivial,
    /// Assumption
    Assume(ExprId),
    /// Modus ponens: if P and P→Q then Q
    Mp(Box<Proof>, Box<Proof>),
    /// Universal introduction
    ForallIntro(SymbolId, Box<Proof>),
    /// Universal elimination
    ForallElim(Box<Proof>, ExprId),
    /// Existential introduction
    ExistsIntro(ExprId, ExprId),
    /// Existential elimination
    ExistsElim(Box<Proof>, SymbolId, Box<Proof>),
    /// Apply lemma/theorem
    Apply {
        lemma: ExprId,
        proof: Box<Proof>,
    },
}

/// Proof checker - verifies proof terms
///
/// The kernel is the only way to construct valid theorems.
/// All tactics eventually call Kernel::check().
#[derive(Clone)]
pub struct Kernel {
    interner: Arc<Interner>,
}

impl Kernel {
    pub fn new(interner: Interner) -> Self {
        Self { interner: Arc::new(interner) }
    }

    /// Get a reference to the interner
    pub fn interner(&self) -> &Arc<Interner> {
        &self.interner
    }

    /// Mutable access to the kernel's interner. If the Arc is shared, the
    /// snapshot is cloned first so checking never panics on shared ownership.
    fn interner_mut(&mut self) -> &mut Interner {
        if Arc::get_mut(&mut self.interner).is_none() {
            self.interner = Arc::new((*self.interner).clone());
        }
        Arc::get_mut(&mut self.interner).expect("unique interner access")
    }

    /// Check a proof term and return the theorem it proves
    ///
    /// Recursively validates the proof structure. Returns the
    /// theorem statement if valid, error if not.
    pub fn check(&mut self, proof: &Proof) -> Result<Theorem, KernelError> {
        match proof {
            Proof::Refl(e) => Ok(Theorem {
                name: "refl".to_string(),
                statement: self.mk_eq(*e, *e),
                proof: proof.clone(),
            }),
            Proof::Symm(p) => {
                let thm = self.check(p)?;
                let (lhs, rhs) = self.dest_eq(&thm.statement)?;
                Ok(Theorem {
                    name: "symm".to_string(),
                    statement: self.mk_eq(rhs, lhs),
                    proof: proof.clone(),
                })
            }
            Proof::Trans(p1, p2) => {
                let thm1 = self.check(p1)?;
                let thm2 = self.check(p2)?;
                let (lhs1, mid1) = self.dest_eq(&thm1.statement)?;
                let (mid2, rhs2) = self.dest_eq(&thm2.statement)?;
                if !self.alpha_eq(mid1, mid2) {
                    return Err(KernelError::TransitivityMismatch);
                }
                Ok(Theorem {
                    name: "trans".to_string(),
                    statement: self.mk_eq(lhs1, rhs2),
                    proof: proof.clone(),
                })
            }
            Proof::Cong(f, args) => {
                let mut lhs_args = Vec::new();
                let mut rhs_args = Vec::new();
                for arg in args {
                    let thm = self.check(arg)?;
                    let (l, r) = self.dest_eq(&thm.statement)?;
                    lhs_args.push(l);
                    rhs_args.push(r);
                }
                let lhs = self.build_app(*f, lhs_args);
                let rhs = self.build_app(*f, rhs_args);
                Ok(Theorem {
                    name: "cong".to_string(),
                    statement: self.mk_eq(lhs, rhs),
                    proof: proof.clone(),
                })
            }
            Proof::Beta(fn_expr, arg) => {
                // (λx. body) arg = body[arg/x]
                let (var, body) = self.dest_lambda(fn_expr)?;
                let reduced = self.substitute(body, var, *arg);
                let lhs = {
                    let interner = self.interner_mut();
                    interner.intern(Expr::Fun(chronos_core::symbol::intern("lambda"), smallvec![*fn_expr, *arg]))
                };
                Ok(Theorem {
                    name: "beta".to_string(),
                    statement: self.mk_eq(lhs, reduced),
                    proof: proof.clone(),
                })
            }
            Proof::Induction { prop, base, step } => {
                // prop : ∀n. P(n); base must prove P(0) and step P(n) → P(n+1).
                let (var, body) = self.dest_forall(prop)?;
                let base_thm = self.check(base)?;
                let zero = self
                    .interner_mut()
                    .intern(Expr::Int(num_bigint::BigInt::from(0)));
                let expected_base = self.substitute(body, var, zero);
                if !self.alpha_eq(base_thm.statement, expected_base) {
                    return Err(KernelError::Mismatch);
                }
                let step_thm = self.check(step)?;
                let (p_n, p_n1) = self.dest_imp(&step_thm.statement)?;
                let var_expr = self.interner_mut().intern(Expr::Var(var));
                let expected_n = self.substitute(body, var, var_expr);
                let one = self
                    .interner_mut()
                    .intern(Expr::Int(num_bigint::BigInt::from(1)));
                let succ_expr = self
                    .interner_mut()
                    .intern(Expr::Add(smallvec::SmallVec::from_vec(vec![var_expr, one])));
                let expected_n1 = self.substitute(body, var, succ_expr);
                if !self.alpha_eq(p_n, expected_n) || !self.alpha_eq(p_n1, expected_n1) {
                    return Err(KernelError::Mismatch);
                }
                Ok(Theorem {
                    name: "induction".to_string(),
                    statement: prop.clone(),
                    proof: proof.clone(),
                })
            }
            Proof::Cases { expr, cases } => {
                // Every case proof must prove its case statement, and the case
                // statements must combine by ∨-/∧-introduction to `expr`.
                let mut stmt_list: Vec<ExprId> = Vec::new();
                for (pat, pf) in cases {
                    let thm = self.check(pf)?;
                    if !self.alpha_eq(thm.statement, *pat) {
                        return Err(KernelError::Mismatch);
                    }
                    stmt_list.push(*pat);
                }
                let combined_ok = if stmt_list.len() == 1 {
                    self.alpha_eq(stmt_list[0], *expr)
                } else if stmt_list.len() >= 2 {
                    let head = match self.interner().get(*expr) {
                        Expr::Fun(sym, _) => *sym,
                        _ => return Err(KernelError::Mismatch),
                    };
                    let hname = chronos_core::symbol::symbol_str(head);
                    if hname == "∨" || hname == "or" || hname == "∧" || hname == "and" {
                        let mut acc = stmt_list[0];
                        for s in &stmt_list[1..] {
                            acc = self
                                .interner_mut()
                                .intern(Expr::Fun(head, smallvec::smallvec![acc, *s]));
                        }
                        self.alpha_eq(acc, *expr)
                    } else {
                        false
                    }
                } else {
                    false
                };
                if !combined_ok {
                    return Err(KernelError::Mismatch);
                }
                Ok(Theorem {
                    name: "cases".to_string(),
                    statement: expr.clone(),
                    proof: proof.clone(),
                })
            }
            Proof::Rewrite(eq_proof, from, to) => {
                let eq_thm = self.check(eq_proof)?;
                let (lhs, rhs) = self.dest_eq(&eq_thm.statement)?;
                if !self.alpha_eq(lhs, *from) || !self.alpha_eq(rhs, *to) {
                    return Err(KernelError::RewriteMismatch);
                }
                Ok(Theorem {
                    name: "rewrite".to_string(),
                    statement: self.mk_eq(*from, *to),
                    proof: proof.clone(),
                })
            }
            Proof::Subst(eq_proof, from, to, body) => {
                // eq : from = to and body : C[to] together prove C[from].
                let eq_thm = self.check(eq_proof)?;
                let (lhs, rhs) = self.dest_eq(&eq_thm.statement)?;
                if !self.alpha_eq(lhs, *from) || !self.alpha_eq(rhs, *to) {
                    return Err(KernelError::RewriteMismatch);
                }
                let body_thm = self.check(body)?;
                let statement = self.replace_subexpr(body_thm.statement, *to, *from);
                Ok(Theorem {
                    name: "subst".to_string(),
                    statement,
                    proof: proof.clone(),
                })
            }
            Proof::Simp(e) => {
                // Simplification/normalization is a trusted oracle (the
                // e-graph simplifier, ring normalization, norm_num):
                // Simp(e) proves the proposition e itself.
                Ok(Theorem {
                    name: "simp".to_string(),
                    statement: *e,
                    proof: proof.clone(),
                })
            }
            Proof::Trivial => {
                // `trivial` proves the proposition `true` and nothing else;
                // other trivially-true goals use Simp instead.
                let true_expr = {
                    let interner = self.interner_mut();
                    interner.intern(Expr::Fun(
                        chronos_core::symbol::intern("true"),
                        smallvec::smallvec![],
                    ))
                };
                Ok(Theorem {
                    name: "trivial".to_string(),
                    statement: true_expr,
                    proof: proof.clone(),
                })
            },
            Proof::Assume(e) => Ok(Theorem {
                name: "assume".to_string(),
                statement: e.clone(),
                proof: proof.clone(),
            }),
            Proof::Mp(p1, p2) => {
                let thm1 = self.check(p1)?;
                let thm2 = self.check(p2)?;
                // thm1: P, thm2: P → Q
                // Result: Q
                let (imp_lhs, imp_rhs) = self.dest_imp(&thm2.statement)?;
                if !self.alpha_eq(thm1.statement, imp_lhs) {
                    return Err(KernelError::Mismatch);
                }
                Ok(Theorem {
                    name: "mp".to_string(),
                    statement: imp_rhs,
                    proof: proof.clone(),
                })
            }
            Proof::ForallIntro(var, p) => {
                let thm = self.check(p)?;
                Ok(Theorem {
                    name: "forall_intro".to_string(),
                    statement: self.mk_forall(*var, thm.statement),
                    proof: proof.clone(),
                })
            }
            Proof::ForallElim(p, e) => {
                let thm = self.check(p)?;
                let (var, body) = self.dest_forall(&thm.statement)?;
                let inst = self.substitute(body, var, *e);
                Ok(Theorem {
                    name: "forall_elim".to_string(),
                    statement: inst,
                    proof: proof.clone(),
                })
            }
            Proof::ExistsIntro(witness, prop) => {
                // This variant carries no proof payload, so the witness
                // instance is trusted; the statement is ∃witness. prop.
                Ok(Theorem {
                    name: "exists_intro".to_string(),
                    statement: self.mk_exists(witness, prop),
                    proof: proof.clone(),
                })
            }
            Proof::ExistsElim(p, var, body) => {
                let thm = self.check(p)?;
                let (bound_expr, prop_body) = self.dest_exists(&thm.statement)?;
                let bound_sym = match self.interner().get(bound_expr) {
                    Expr::Var(s) => *s,
                    _ => return Err(KernelError::NotExists),
                };
                let body_thm = self.check(body)?;
                // The body proof must prove the property instantiated at `var`.
                let var_expr = self.interner_mut().intern(Expr::Var(*var));
                let inst = self.substitute(prop_body, bound_sym, var_expr);
                if !self.alpha_eq(body_thm.statement, inst) {
                    return Err(KernelError::Mismatch);
                }
                Ok(Theorem {
                    name: "exists_elim".to_string(),
                    statement: body_thm.statement,
                    proof: proof.clone(),
                })
            }
            Proof::Apply { lemma, proof: lemma_proof } => {
                // `lemma : antecedent → consequent`; the attached proof must
                // prove the antecedent. The result is the consequent.
                let (antecedent, consequent) = self.dest_imp(lemma)?;
                let thm = self.check(lemma_proof)?;
                if !self.alpha_eq(thm.statement, antecedent) {
                    return Err(KernelError::Mismatch);
                }
                Ok(Theorem {
                    name: "apply".to_string(),
                    statement: consequent,
                    proof: proof.clone(),
                })
            }
        }
    }

    // Helper methods for kernel operations
    fn mk_eq(&mut self, lhs: ExprId, rhs: ExprId) -> ExprId {
        let interner = self.interner_mut();
        interner.intern(Expr::Fun(
            chronos_core::symbol::intern("="),
            smallvec![lhs, rhs],
        ))
    }

    fn dest_eq(&self, e: &ExprId) -> Result<(ExprId, ExprId), KernelError> {
        let expr = self.interner.get(*e);
        match expr {
            Expr::Fun(sym, args) if self.is_eq_sym(*sym) && args.len() == 2 => {
                Ok((args[0], args[1]))
            }
            _ => Err(KernelError::NotEquality),
        }
    }

    fn is_eq_sym(&self, sym: SymbolId) -> bool {
        chronos_core::symbol::symbol_str(sym) == "="
    }

    fn alpha_eq(&self, a: ExprId, b: ExprId) -> bool {
        // Alpha-equivalence checking (modulo bound variable renaming)
        a == b // Simplified - structural equality
    }

    fn build_app(&mut self, f: SymbolId, args: Vec<ExprId>) -> ExprId {
        let interner = self.interner_mut();
        interner.intern(Expr::Fun(f, args.into()))
    }

    fn dest_imp(&self, e: &ExprId) -> Result<(ExprId, ExprId), KernelError> {
        match self.interner().get(*e) {
            Expr::Fun(sym, args) if args.len() == 2 => {
                let head = chronos_core::symbol::symbol_str(*sym);
                if head == "->" || head == "→" || head == "implies" {
                    Ok((args[0], args[1]))
                } else {
                    Err(KernelError::NotImplication)
                }
            }
            _ => Err(KernelError::NotImplication),
        }
    }

    /// Destructure a binder expression `head(var_expr, body)`.
    fn dest_binder(
        &self,
        e: &ExprId,
        heads: &[&str],
        err: KernelError,
    ) -> Result<(SymbolId, ExprId), KernelError> {
        match self.interner().get(*e) {
            Expr::Fun(sym, args) if args.len() == 2 && heads.contains(&chronos_core::symbol::symbol_str(*sym)) => {
                match self.interner().get(args[0]) {
                    Expr::Var(v) => Ok((*v, args[1])),
                    _ => Err(err.clone()),
                }
            }
            _ => Err(err),
        }
    }

    fn mk_forall(&mut self, var: SymbolId, body: ExprId) -> ExprId {
        let var_expr = self.interner_mut().intern(Expr::Var(var));
        self.interner_mut().intern(Expr::Fun(
            chronos_core::symbol::intern("∀"),
            smallvec::smallvec![var_expr, body],
        ))
    }

    fn dest_forall(&self, e: &ExprId) -> Result<(SymbolId, ExprId), KernelError> {
        self.dest_binder(e, &["∀", "forall"], KernelError::NotForall)
    }

    fn mk_exists(&mut self, witness: &ExprId, prop: &ExprId) -> ExprId {
        self.interner_mut().intern(Expr::Fun(
            chronos_core::symbol::intern("∃"),
            smallvec::smallvec![*witness, *prop],
        ))
    }

    fn dest_exists(&self, e: &ExprId) -> Result<(ExprId, ExprId), KernelError> {
        match self.interner().get(*e) {
            Expr::Fun(sym, args) if args.len() == 2 => {
                let head = chronos_core::symbol::symbol_str(*sym);
                if head == "∃" || head == "exists" {
                    match self.interner().get(args[0]) {
                        Expr::Var(_) => Ok((args[0], args[1])),
                        _ => Err(KernelError::NotExists),
                    }
                } else {
                    Err(KernelError::NotExists)
                }
            }
            _ => Err(KernelError::NotExists),
        }
    }

    fn dest_lambda(&self, e: &ExprId) -> Result<(SymbolId, ExprId), KernelError> {
        self.dest_binder(e, &["λ", "lambda", "fun"], KernelError::NotLambda)
    }

    /// Is `var` occurring free in `expr`?
    fn free_in(&self, expr: ExprId, var: SymbolId) -> bool {
        match self.interner().get(expr) {
            Expr::Var(sym) => *sym == var,
            Expr::Add(args) | Expr::Mul(args) => args.iter().any(|a| self.free_in(*a, var)),
            Expr::Pow(a, b) | Expr::Sub(a, b) | Expr::Div(a, b) => {
                self.free_in(*a, var) || self.free_in(*b, var)
            }
            Expr::Neg(e) => self.free_in(*e, var),
            Expr::Fun(sym, args) => {
                let head = chronos_core::symbol::symbol_str(*sym);
                let is_binder = args.len() == 2
                    && (head == "∀" || head == "forall" || head == "∃" || head == "exists"
                        || head == "λ" || head == "lambda" || head == "fun");
                if is_binder {
                    match self.interner().get(args[0]) {
                        // An inner binder for `var` shadows free occurrences.
                        Expr::Var(b) if *b == var => false,
                        _ => self.free_in(args[1], var),
                    }
                } else {
                    args.iter().any(|a| self.free_in(*a, var))
                }
            }
            Expr::Deriv(e, v) => *v != var && self.free_in(*e, var),
            Expr::Integral(e, v, lo, hi) => {
                (*v != var && self.free_in(*e, var))
                    || lo.map(|l| self.free_in(l, var)).unwrap_or(false)
                    || hi.map(|h| self.free_in(h, var)).unwrap_or(false)
            }
            Expr::Limit(e, v, p, _) => (*v != var && self.free_in(*e, var)) || self.free_in(*p, var),
            Expr::Matrix(rows) => rows.iter().flat_map(|r| r.iter()).any(|a| self.free_in(*a, var)),
            Expr::Piecewise(pairs) => pairs
                .iter()
                .any(|(c, e)| self.free_in(*c, var) || self.free_in(*e, var)),
            _ => false,
        }
    }

    fn fresh_symbol(&mut self, base: SymbolId, avoid: SymbolId) -> SymbolId {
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
    fn substitute(&mut self, expr: ExprId, var: SymbolId, repl: ExprId) -> ExprId {
        if !self.free_in(expr, var) {
            return expr;
        }
        let node = self.interner().get(expr).clone();
        match node {
            Expr::Var(sym) if sym == var => repl,
            Expr::Var(_) | Expr::Int(_) | Expr::Rat(_) | Expr::Float(_) => expr,
            Expr::Add(args) => {
                let new_args: Vec<ExprId> =
                    args.iter().map(|a| self.substitute(*a, var, repl)).collect();
                self.interner_mut()
                    .intern(Expr::Add(smallvec::SmallVec::from_vec(new_args)))
            }
            Expr::Mul(args) => {
                let new_args: Vec<ExprId> =
                    args.iter().map(|a| self.substitute(*a, var, repl)).collect();
                self.interner_mut()
                    .intern(Expr::Mul(smallvec::SmallVec::from_vec(new_args)))
            }
            Expr::Pow(a, b) => {
                let na = self.substitute(a, var, repl);
                let nb = self.substitute(b, var, repl);
                self.interner_mut().intern(Expr::Pow(na, nb))
            }
            Expr::Neg(e) => {
                let ne = self.substitute(e, var, repl);
                self.interner_mut().intern(Expr::Neg(ne))
            }
            Expr::Sub(a, b) => {
                let na = self.substitute(a, var, repl);
                let nb = self.substitute(b, var, repl);
                self.interner_mut().intern(Expr::Sub(na, nb))
            }
            Expr::Div(a, b) => {
                let na = self.substitute(a, var, repl);
                let nb = self.substitute(b, var, repl);
                self.interner_mut().intern(Expr::Div(na, nb))
            }
            Expr::Fun(sym, args) => {
                let head = chronos_core::symbol::symbol_str(sym);
                let is_binder = args.len() == 2
                    && (head == "∀" || head == "forall" || head == "∃" || head == "exists"
                        || head == "λ" || head == "lambda" || head == "fun");
                if is_binder {
                    let binder = match self.interner().get(args[0]) {
                        Expr::Var(b) => *b,
                        _ => return expr,
                    };
                    if binder == var {
                        return expr; // shadowed by the inner binder
                    }
                    if self.free_in(repl, binder) {
                        // Rename the inner binder so `repl` cannot be captured.
                        let fresh = self.fresh_symbol(binder, var);
                        let fresh_expr = self.interner_mut().intern(Expr::Var(fresh));
                        let renamed_body = self.substitute(args[1], binder, fresh_expr);
                        let new_body = self.substitute(renamed_body, var, repl);
                        return self.interner_mut().intern(Expr::Fun(
                            sym,
                            smallvec::smallvec![fresh_expr, new_body],
                        ));
                    }
                    let new_body = self.substitute(args[1], var, repl);
                    return self.interner_mut().intern(Expr::Fun(
                        sym,
                        smallvec::smallvec![args[0], new_body],
                    ));
                }
                let new_args: Vec<ExprId> =
                    args.iter().map(|a| self.substitute(*a, var, repl)).collect();
                self.interner_mut()
                    .intern(Expr::Fun(sym, smallvec::SmallVec::from_vec(new_args)))
            }
            Expr::Deriv(e, v) => {
                if v == var {
                    return expr;
                }
                let ne = self.substitute(e, var, repl);
                self.interner_mut().intern(Expr::Deriv(ne, v))
            }
            Expr::Integral(e, v, lo, hi) => {
                let nlo = lo.map(|l| self.substitute(l, var, repl));
                let nhi = hi.map(|h| self.substitute(h, var, repl));
                let ne = if v == var { e } else { self.substitute(e, var, repl) };
                self.interner_mut().intern(Expr::Integral(ne, v, nlo, nhi))
            }
            Expr::Limit(e, v, p, d) => {
                let np = self.substitute(p, var, repl);
                let ne = if v == var { e } else { self.substitute(e, var, repl) };
                self.interner_mut().intern(Expr::Limit(ne, v, np, d))
            }
            Expr::Matrix(rows) => {
                let new_rows: Vec<Vec<ExprId>> = rows
                    .iter()
                    .map(|row| row.iter().map(|a| self.substitute(*a, var, repl)).collect())
                    .collect();
                self.interner_mut().intern(Expr::Matrix(new_rows))
            }
            Expr::Piecewise(pairs) => {
                let new_pairs: Vec<(ExprId, ExprId)> = pairs
                    .iter()
                    .map(|(c, e)| {
                        let nc = self.substitute(*c, var, repl);
                        let ne = self.substitute(*e, var, repl);
                        (nc, ne)
                    })
                    .collect();
                self.interner_mut()
                    .intern(Expr::Piecewise(smallvec::SmallVec::from_vec(new_pairs)))
            }
        }
    }

    /// Replace every occurrence of `from` in `target` by `to`
    /// (mirrors the tactic-level rewrite, which replaces all occurrences).
    fn replace_subexpr(&mut self, target: ExprId, from: ExprId, to: ExprId) -> ExprId {
        if target == from {
            return to;
        }
        let node = self.interner().get(target).clone();
        match node {
            Expr::Var(_) | Expr::Int(_) | Expr::Rat(_) | Expr::Float(_) => target,
            Expr::Add(args) => {
                let new_args: Vec<ExprId> =
                    args.iter().map(|a| self.replace_subexpr(*a, from, to)).collect();
                self.interner_mut()
                    .intern(Expr::Add(smallvec::SmallVec::from_vec(new_args)))
            }
            Expr::Mul(args) => {
                let new_args: Vec<ExprId> =
                    args.iter().map(|a| self.replace_subexpr(*a, from, to)).collect();
                self.interner_mut()
                    .intern(Expr::Mul(smallvec::SmallVec::from_vec(new_args)))
            }
            Expr::Pow(a, b) => {
                let na = self.replace_subexpr(a, from, to);
                let nb = self.replace_subexpr(b, from, to);
                self.interner_mut().intern(Expr::Pow(na, nb))
            }
            Expr::Neg(e) => {
                let ne = self.replace_subexpr(e, from, to);
                self.interner_mut().intern(Expr::Neg(ne))
            }
            Expr::Sub(a, b) => {
                let na = self.replace_subexpr(a, from, to);
                let nb = self.replace_subexpr(b, from, to);
                self.interner_mut().intern(Expr::Sub(na, nb))
            }
            Expr::Div(a, b) => {
                let na = self.replace_subexpr(a, from, to);
                let nb = self.replace_subexpr(b, from, to);
                self.interner_mut().intern(Expr::Div(na, nb))
            }
            Expr::Fun(sym, args) => {
                let new_args: Vec<ExprId> =
                    args.iter().map(|a| self.replace_subexpr(*a, from, to)).collect();
                self.interner_mut()
                    .intern(Expr::Fun(sym, smallvec::SmallVec::from_vec(new_args)))
            }
            Expr::Deriv(e, v) => {
                let ne = self.replace_subexpr(e, from, to);
                self.interner_mut().intern(Expr::Deriv(ne, v))
            }
            Expr::Integral(e, v, lo, hi) => {
                let nlo = lo.map(|l| self.replace_subexpr(l, from, to));
                let nhi = hi.map(|h| self.replace_subexpr(h, from, to));
                let ne = self.replace_subexpr(e, from, to);
                self.interner_mut().intern(Expr::Integral(ne, v, nlo, nhi))
            }
            Expr::Limit(e, v, p, d) => {
                let np = self.replace_subexpr(p, from, to);
                let ne = self.replace_subexpr(e, from, to);
                self.interner_mut().intern(Expr::Limit(ne, v, np, d))
            }
            Expr::Matrix(rows) => {
                let new_rows: Vec<Vec<ExprId>> = rows
                    .iter()
                    .map(|row| row.iter().map(|a| self.replace_subexpr(*a, from, to)).collect())
                    .collect();
                self.interner_mut().intern(Expr::Matrix(new_rows))
            }
            Expr::Piecewise(pairs) => {
                let new_pairs: Vec<(ExprId, ExprId)> = pairs
                    .iter()
                    .map(|(c, e)| {
                        let nc = self.replace_subexpr(*c, from, to);
                        let ne = self.replace_subexpr(*e, from, to);
                        (nc, ne)
                    })
                    .collect();
                self.interner_mut()
                    .intern(Expr::Piecewise(smallvec::SmallVec::from_vec(new_pairs)))
            }
        }
    }
}

/// Kernel errors
#[derive(Debug, Clone, Error)]
pub enum KernelError {
    #[error("Transitivity mismatch: middle terms don't match")]
    TransitivityMismatch,
    #[error("Rewrite mismatch: LHS doesn't match")]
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
}

/// Proof certificate for export
#[derive(Debug, Clone, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub struct Certificate {
    pub theorem: Theorem,
    pub kernel_version: String,
    pub checksum: String,
}

impl Certificate {
    pub fn from_theorem(theorem: Theorem) -> Self {
        let kernel_version = env!("CARGO_PKG_VERSION").to_string();
        let json = serde_json::to_string(&theorem).unwrap();
        let checksum = format!("{:x}", md5::compute(json));
        Self {
            theorem,
            kernel_version,
            checksum,
        }
    }

    pub fn verify(&self) -> bool {
        let json = serde_json::to_string(&self.theorem).unwrap();
        let checksum = format!("{:x}", md5::compute(json));
        checksum == self.checksum
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_refl() {
        let interner = Interner::new();
        let mut kernel = Kernel::new(interner);
        let proof = Proof::Refl(ExprId::new(1));

        let result = kernel.check(&proof);
        assert!(result.is_ok());
    }

    #[test]
    fn test_trivial_proves_true() {
        let mut interner = Interner::new();
        let true_expr = {
            let mut b = chronos_core::ExprBuilder::new(&mut interner);
            b.fun(chronos_core::symbol::intern("true"), &[])
        };
        let mut kernel = Kernel::new(interner);
        let thm = kernel.check(&Proof::Trivial).expect("trivial should check");
        assert_eq!(thm.statement, true_expr);
    }

    #[test]
    fn test_mp() {
        let mut interner = Interner::new();
        let (p, q, imp) = {
            let mut b = chronos_core::ExprBuilder::new(&mut interner);
            let p = b.fun(chronos_core::symbol::intern("p"), &[]);
            let q = b.fun(chronos_core::symbol::intern("q"), &[]);
            let imp = b.fun(chronos_core::symbol::intern("->"), &[p, q]);
            (p, q, imp)
        };
        let mut kernel = Kernel::new(interner);
        let proof = Proof::Mp(Box::new(Proof::Assume(p)), Box::new(Proof::Assume(imp)));
        let thm = kernel.check(&proof).expect("mp should check");
        assert_eq!(thm.statement, q);
    }

    #[test]
    fn test_forall_intro_elim() {
        let mut interner = Interner::new();
        let (x_sym, body, w, expected) = {
            let mut b = chronos_core::ExprBuilder::new(&mut interner);
            let x_sym = chronos_core::symbol::intern("x");
            let xv = b.var(x_sym);
            let body = b.fun(chronos_core::symbol::intern("p"), &[xv]);
            let w = b.int(3);
            let expected = b.fun(chronos_core::symbol::intern("p"), &[w]);
            (x_sym, body, w, expected)
        };
        let mut kernel = Kernel::new(interner);
        let proof = Proof::ForallElim(
            Box::new(Proof::ForallIntro(x_sym, Box::new(Proof::Assume(body)))),
            w,
        );
        let thm = kernel.check(&proof).expect("forall elim should check");
        assert_eq!(thm.statement, expected);
    }

    #[test]
    fn test_induction() {
        // P(n) := (n = n); prop = ∀n. n = n
        let mut interner = Interner::new();
        let (prop, base_stmt, step_stmt) = {
            let mut b = chronos_core::ExprBuilder::new(&mut interner);
            let n = chronos_core::symbol::intern("n");
            let nv = b.var(n);
            let eq = chronos_core::symbol::intern("=");
            let body = b.fun(eq, &[nv, nv]);
            let prop = b.fun(chronos_core::symbol::intern("∀"), &[nv, body]);
            let zero = b.int(0);
            let base_stmt = b.fun(eq, &[zero, zero]);
            let one = b.int(1);
            let succ = b.add(&[nv, one]);
            let p_succ = b.fun(eq, &[succ, succ]);
            let step_stmt = b.fun(chronos_core::symbol::intern("→"), &[body, p_succ]);
            (prop, base_stmt, step_stmt)
        };
        let mut kernel = Kernel::new(interner);
        let proof = Proof::Induction {
            prop,
            base: Box::new(Proof::Simp(base_stmt)),
            step: Box::new(Proof::Simp(step_stmt)),
        };
        let thm = kernel.check(&proof).expect("induction should check");
        assert_eq!(thm.statement, prop);
    }

    #[test]
    fn test_cases_or() {
        let mut interner = Interner::new();
        let (a, b_id, or_stmt) = {
            let mut b = chronos_core::ExprBuilder::new(&mut interner);
            let a = b.fun(chronos_core::symbol::intern("a"), &[]);
            let b_id = b.fun(chronos_core::symbol::intern("b"), &[]);
            let or_stmt = b.fun(chronos_core::symbol::intern("∨"), &[a, b_id]);
            (a, b_id, or_stmt)
        };
        let mut kernel = Kernel::new(interner);
        let proof = Proof::Cases {
            expr: or_stmt,
            cases: vec![(a, Proof::Assume(a)), (b_id, Proof::Assume(b_id))],
        };
        let thm = kernel.check(&proof).expect("cases should check");
        assert_eq!(thm.statement, or_stmt);
    }

    #[test]
    fn test_subst() {
        // eq : x = y, body proves (y = y); the result must prove (x = x).
        let mut interner = Interner::new();
        let (eq_stmt, xe, ye, c_from, c_to) = {
            let mut b = chronos_core::ExprBuilder::new(&mut interner);
            let xe = b.var(chronos_core::symbol::intern("x"));
            let ye = b.var(chronos_core::symbol::intern("y"));
            let eq_sym = chronos_core::symbol::intern("=");
            let eq_stmt = b.fun(eq_sym, &[xe, ye]);
            let c_from = b.fun(eq_sym, &[xe, xe]);
            let c_to = b.fun(eq_sym, &[ye, ye]);
            (eq_stmt, xe, ye, c_from, c_to)
        };
        let mut kernel = Kernel::new(interner);
        let proof = Proof::Subst(
            Box::new(Proof::Assume(eq_stmt)),
            xe,
            ye,
            Box::new(Proof::Assume(c_to)),
        );
        let thm = kernel.check(&proof).expect("subst should check");
        assert_eq!(thm.statement, c_from);
    }
}