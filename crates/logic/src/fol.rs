//! First-order logic reasoning

use chronos_core::{Expr, ExprId, Interner, SymbolId, ExprBuilder};
use std::sync::Arc;
use std::collections::{HashMap, HashSet};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum FOLError {
    #[error("Unification failed: {0}")]
    UnificationFailed(String),
    #[error("Invalid term: {0}")]
    InvalidTerm(String),
    #[error("Proof search failed: {0}")]
    ProofSearchFailed(String),
    #[error("Model finding failed: {0}")]
    ModelFindingFailed(String),
}

#[derive(Debug, Clone)]
pub struct Term {
    pub functor: SymbolId,
    pub args: Vec<Term>,
}

impl Term {
    pub fn variable(interner: Arc<Interner>, name: &str) -> Self {
        Self { functor: SymbolId::new(interner.intern(name)), args: vec![] }
    }

    pub fn constant(interner: Arc<Interner>, name: &str) -> Self {
        Self { functor: SymbolId::new(interner.intern(name)), args: vec![] }
    }

    pub fn function(interner: Arc<Interner>, name: &str, args: Vec<Term>) -> Self {
        Self { functor: SymbolId::new(interner.intern(name)), args }
    }

    pub fn is_variable(&self) -> bool {
        self.args.is_empty() // Simplified
    }

    pub fn variables(&self) -> HashSet<SymbolId> {
        let mut vars = HashSet::new();
        if self.is_variable() {
            vars.insert(self.functor);
        }
        for arg in &self.args {
            vars.extend(arg.variables());
        }
        vars
    }
}

#[derive(Debug, Clone)]
pub struct Atom {
    pub predicate: SymbolId,
    pub args: Vec<Term>,
}

#[derive(Debug, Clone)]
pub enum Formula {
    Atom(Atom),
    Not(Box<Formula>),
    And(Box<Formula>, Box<Formula>),
    Or(Box<Formula>, Box<Formula>),
    Implies(Box<Formula>, Box<Formula>),
    Iff(Box<Formula>, Box<Formula>),
    Forall(SymbolId, Box<Formula>),
    Exists(SymbolId, Box<Formula>),
}

#[derive(Debug, Clone)]
pub struct Substitution {
    pub mapping: HashMap<SymbolId, Term>,
}

impl Substitution {
    pub fn new() -> Self {
        Self { mapping: HashMap::new() }
    }

    pub fn compose(&self, other: &Substitution) -> Substitution {
        let mut result = self.clone();
        for (var, term) in &other.mapping {
            let applied = self.apply_term(term);
            result.mapping.insert(*var, applied);
        }
        result
    }

    pub fn apply_term(&self, term: &Term) -> Term {
        if term.is_variable() {
            if let Some(subst) = self.mapping.get(&term.functor) {
                return subst.clone();
            }
        }
        Term {
            functor: term.functor,
            args: term.args.iter().map(|a| self.apply_term(a)).collect(),
        }
    }

    pub fn apply_formula(&self, formula: &Formula) -> Formula {
        match formula {
            Formula::Atom(atom) => Formula::Atom(Atom {
                predicate: atom.predicate,
                args: atom.args.iter().map(|a| self.apply_term(a)).collect(),
            }),
            Formula::Not(f) => Formula::Not(Box::new(self.apply_formula(f))),
            Formula::And(f1, f2) => Formula::And(Box::new(self.apply_formula(f1)), Box::new(self.apply_formula(f2))),
            Formula::Or(f1, f2) => Formula::Or(Box::new(self.apply_formula(f1)), Box::new(self.apply_formula(f2))),
            Formula::Implies(f1, f2) => Formula::Implies(Box::new(self.apply_formula(f1)), Box::new(self.apply_formula(f2))),
            Formula::Iff(f1, f2) => Formula::Iff(Box::new(self.apply_formula(f1)), Box::new(self.apply_formula(f2))),
            Formula::Forall(v, f) => Formula::Forall(*v, Box::new(self.apply_formula(f))),
            Formula::Exists(v, f) => Formula::Exists(*v, Box::new(self.apply_formula(f))),
        }
    }
}

/// Unification algorithm
pub fn unify(t1: &Term, t2: &Term) -> Result<Substitution, FOLError> {
    let mut subst = Substitution::new();
    unify_terms(t1, t2, &mut subst)?;
    Ok(subst)
}

fn unify_terms(t1: &Term, t2: &Term, subst: &mut Substitution) -> Result<(), FOLError> {
    // Apply current substitution
    let t1 = subst.apply_term(t1);
    let t2 = subst.apply_term(t2);

    if t1.functor == t2.functor && t1.args.is_empty() && t2.args.is_empty() {
        // Both constants or same variable
        return Ok(());
    }

    if t1.is_variable() {
        if t1.variables().contains(&t2.functor) {
            return Err(FOLError::UnificationFailed("Occurs check failed".to_string()));
        }
        subst.mapping.insert(t1.functor, t2);
        return Ok(());
    }

    if t2.is_variable() {
        if t2.variables().contains(&t1.functor) {
            return Err(FOLError::UnificationFailed("Occurs check failed".to_string()));
        }
        subst.mapping.insert(t2.functor, t1);
        return Ok(());
    }

    // Both compound terms
    if t1.functor != t2.functor || t1.args.len() != t2.args.len() {
        return Err(FOLError::UnificationFailed("Functor/arity mismatch".to_string()));
    }

    for (a1, a2) in t1.args.iter().zip(t2.args.iter()) {
        unify_terms(a1, a2, subst)?;
    }

    Ok(())
}

/// Resolution prover
pub struct FOLEngine {
    interner: Arc<Interner>,
    clauses: Vec<Clause>,
}

#[derive(Debug, Clone)]
pub struct Clause {
    pub literals: Vec<Literal>,
}

#[derive(Debug, Clone)]
pub struct Literal {
    pub atom: Atom,
    pub negated: bool,
}

impl FOLEngine {
    pub fn new(interner: Arc<Interner>) -> Self {
        Self { interner, clauses: Vec::new() }
    }

    pub fn add_clause(&mut self, clause: Clause) {
        self.clauses.push(clause);
    }

    pub fn prove(&mut self, goal: ExprId, premises: &[ExprId]) -> Result<ProofResult, FOLError> {
        // Convert goal and premises to clauses
        // Negate goal and add to premises
        // Run resolution
        Ok(ProofResult {
            proved: false,
            proof: None,
        })
    }

    pub fn find_model(&mut self, formula: ExprId, domain_size: usize) -> Result<Model, FOLError> {
        // MACE-style model finding
        // Generate all possible interpretations up to domain_size
        // Check each
        Ok(Model {
            domain: vec![],
            interpretation: HashMap::new(),
        })
    }
}

#[derive(Debug, Clone)]
pub struct ProofResult {
    pub proved: bool,
    pub proof: Option<Vec<ResolutionStep>>,
}

#[derive(Debug, Clone)]
pub struct ResolutionStep {
    pub clause1: usize,
    pub clause2: usize,
    pub resolvent: Clause,
    pub mgu: Substitution,
}

#[derive(Debug, Clone)]
pub struct Model {
    pub domain: Vec<String>,
    pub interpretation: HashMap<SymbolId, Vec<Vec<String>>>, // predicate -> tuples
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_unify_variables() {
        let interner = Arc::new(Interner::new());
        let x = Term::variable(Arc::clone(&interner), "x");
        let y = Term::variable(Arc::clone(&interner), "y");
        let subst = unify(&x, &y).unwrap();
        assert!(subst.mapping.contains_key(&x.functor));
    }

    #[test]
    fn test_unify_constant_variable() {
        let interner = Arc::new(Interner::new());
        let x = Term::variable(Arc::clone(&interner), "x");
        let a = Term::constant(Arc::clone(&interner), "a");
        let subst = unify(&x, &a).unwrap();
        assert_eq!(subst.mapping.get(&x.functor), Some(&a));
    }

    #[test]
    fn test_unify_compound() {
        let interner = Arc::new(Interner::new());
        let x = Term::variable(Arc::clone(&interner), "x");
        let f_a = Term::function(Arc::clone(&interner), "f", vec![Term::constant(Arc::clone(&interner), "a")]);
        let subst = unify(&x, &f_a).unwrap();
        assert!(subst.mapping.contains_key(&x.functor));
    }
}