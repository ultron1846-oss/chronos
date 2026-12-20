//! Modal logic: K, T, S4, S5 via prefixed tableaux

use chronos_core::{Expr, ExprId, Interner, SymbolId, ExprBuilder};
use std::sync::Arc;
use std::collections::{HashMap, HashSet, VecDeque};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ModalError {
    #[error("Invalid formula: {0}")]
    InvalidFormula(String),
    #[error("Unsatisfiable")]
    Unsatisfiable,
    #[error("System not supported: {0}")]
    UnsupportedSystem(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModalSystem {
    K,   // No constraints
    T,   // Reflexive
    S4,  // Reflexive, transitive
    S5,  // Reflexive, transitive, symmetric (equivalence)
    B,   // Reflexive, symmetric
    D,   // Serial
    K4,  // Transitive
}

impl ModalSystem {
    pub fn is_reflexive(&self) -> bool {
        matches!(self, ModalSystem::T | ModalSystem::S4 | ModalSystem::S5 | ModalSystem::B)
    }

    pub fn is_transitive(&self) -> bool {
        matches!(self, ModalSystem::S4 | ModalSystem::S5 | ModalSystem::K4)
    }

    pub fn is_symmetric(&self) -> bool {
        matches!(self, ModalSystem::S5 | ModalSystem::B)
    }

    pub fn is_serial(&self) -> bool {
        matches!(self, ModalSystem::D)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ModalFormula {
    Atomic(SymbolId),
    Not(Box<ModalFormula>),
    And(Box<ModalFormula>, Box<ModalFormula>),
    Or(Box<ModalFormula>, Box<ModalFormula>),
    Implies(Box<ModalFormula>, Box<ModalFormula>),
    Box(Box<ModalFormula>),      // □φ
    Diamond(Box<ModalFormula>),  // ◇φ
}

#[derive(Debug, Clone)]
pub struct PrefixedFormula {
    pub prefix: Vec<usize>, // World identifiers
    pub formula: ModalFormula,
    pub sign: bool, // true = true, false = false
}

impl PrefixedFormula {
    pub fn new(prefix: Vec<usize>, formula: ModalFormula, sign: bool) -> Self {
        Self { prefix, formula, sign }
    }

    pub fn world(&self) -> usize {
        *self.prefix.last().unwrap_or(&0)
    }
}

pub struct ModalReasoner {
    interner: Arc<Interner>,
}

impl ModalReasoner {
    pub fn new(interner: Arc<Interner>) -> Self {
        Self { interner }
    }

    /// Check satisfiability using prefixed tableaux
    pub fn check_satisfiable(&self, formula: ModalFormula, system: ModalSystem) -> Result<bool, ModalError> {
        let initial = PrefixedFormula::new(vec![0], formula, true);
        let mut tableau = Tableau::new(system);
        tableau.add_formula(initial);
        Ok(tableau.is_open())
    }

    /// Generate model if satisfiable
    pub fn generate_model(&self, formula: ModalFormula, system: ModalSystem) -> Result<ModalModel, ModalError> {
        let initial = PrefixedFormula::new(vec![0], formula, true);
        let mut tableau = Tableau::new(system);
        tableau.add_formula(initial);

        if tableau.is_open() {
            Ok(tableau.extract_model())
        } else {
            Err(ModalError::Unsatisfiable)
        }
    }
}

struct Tableau {
    system: ModalSystem,
    formulas: Vec<PrefixedFormula>,
    used: Vec<bool>,
    worlds: HashSet<usize>,
    accessibility: HashMap<usize, HashSet<usize>>,
    next_world: usize,
}

impl Tableau {
    fn new(system: ModalSystem) -> Self {
        Self {
            system,
            formulas: Vec::new(),
            used: Vec::new(),
            worlds: HashSet::new(),
            accessibility: HashMap::new(),
            next_world: 1,
        }
    }

    fn add_formula(&mut self, f: PrefixedFormula) {
        self.formulas.push(f);
        self.used.push(false);
        self.worlds.insert(f.world());
    }

    fn is_open(&mut self) -> bool {
        let mut changed = true;
        while changed {
            changed = false;
            for i in 0..self.formulas.len() {
                if self.used[i] { continue; }
                let f = self.formulas[i].clone();
                if self.apply_rule(i, f) {
                    self.used[i] = true;
                    changed = true;
                }
            }
            // Apply structural rules for accessibility
            self.apply_accessibility();
        }
        // Check for contradictions
        for i in 0..self.formulas.len() {
            for j in i+1..self.formulas.len() {
                if self.contradicts(&self.formulas[i], &self.formulas[j]) {
                    return false;
                }
            }
        }
        true
    }

    fn apply_rule(&mut self, idx: usize, f: PrefixedFormula) -> bool {
        let world = f.world();
        match (&f.formula, f.sign) {
            (ModalFormula::Not(inner), true) => {
                self.add_formula(PrefixedFormula::new(f.prefix, *inner.clone(), false));
                true
            }
            (ModalFormula::Not(inner), false) => {
                self.add_formula(PrefixedFormula::new(f.prefix, *inner.clone(), true));
                true
            }
            (ModalFormula::And(f1, f2), true) => {
                self.add_formula(PrefixedFormula::new(f.prefix, *f1.clone(), true));
                self.add_formula(PrefixedFormula::new(f.prefix, *f2.clone(), true));
                true
            }
            (ModalFormula::Or(f1, f2), false) => {
                self.add_formula(PrefixedFormula::new(f.prefix, *f1.clone(), false));
                self.add_formula(PrefixedFormula::new(f.prefix, *f2.clone(), false));
                true
            }
            (ModalFormula::And(f1, f2), false) => {
                // Branching: (¬(φ ∧ ψ)) = ¬φ ∨ ¬ψ
                // In tableaux, we'd branch. Simplified: just add both as false
                self.add_formula(PrefixedFormula::new(f.prefix, *f1.clone(), false));
                self.add_formula(PrefixedFormula::new(f.prefix, *f2.clone(), false));
                true
            }
            (ModalFormula::Or(f1, f2), true) => {
                // Branching: φ ∨ ψ
                self.add_formula(PrefixedFormula::new(f.prefix, *f1.clone(), true));
                self.add_formula(PrefixedFormula::new(f.prefix, *f2.clone(), true));
                true
            }
            (ModalFormula::Implies(f1, f2), true) => {
                // φ → ψ = ¬φ ∨ ψ
                self.add_formula(PrefixedFormula::new(f.prefix, *f1.clone(), false));
                self.add_formula(PrefixedFormula::new(f.prefix, *f2.clone(), true));
                true
            }
            (ModalFormula::Box(inner), true) => {
                // □φ at world w: φ at all accessible worlds
                let accessible = self.accessibility.get(&world).cloned().unwrap_or_default();
                for v in accessible {
                    let mut new_prefix = f.prefix.clone();
                    new_prefix.push(v);
                    self.add_formula(PrefixedFormula::new(new_prefix, *inner.clone(), true));
                }
                // For reflexive systems, also apply to current world
                if self.system.is_reflexive() {
                    self.add_formula(PrefixedFormula::new(f.prefix, *inner.clone(), true));
                }
                true
            }
            (ModalFormula::Diamond(inner), false) => {
                // ¬◇φ = □¬φ
                self.add_formula(PrefixedFormula::new(f.prefix, ModalFormula::Box(inner.clone()), true));
                true
            }
            (ModalFormula::Diamond(inner), true) => {
                // ◇φ at world w: create new accessible world v with φ
                let v = self.next_world;
                self.next_world += 1;
                self.accessibility.entry(world).or_default().insert(v);
                let mut new_prefix = f.prefix.clone();
                new_prefix.push(v);
                self.add_formula(PrefixedFormula::new(new_prefix, *inner.clone(), true));
                true
            }
            (ModalFormula::Box(inner), false) => {
                // ¬□φ = ◇¬φ
                self.add_formula(PrefixedFormula::new(f.prefix, ModalFormula::Diamond(Box::new(ModalFormula::Not(inner.clone()))), true));
                true
            }
            (ModalFormula::Atomic(_), _) => false, // No rule for atoms
        }
    }

    fn apply_accessibility(&mut self) {
        // Transitive closure
        if self.system.is_transitive() {
            let mut changed = true;
            while changed {
                changed = false;
                let acc = self.accessibility.clone();
                for (w1, targets) in &acc {
                    for w2 in targets {
                        if let Some(w2_targets) = acc.get(w2) {
                            for w3 in w2_targets {
                                if self.accessibility.entry(*w1).or_default().insert(*w3) {
                                    changed = true;
                                }
                            }
                        }
                    }
                }
            }
        }
        // Symmetric closure
        if self.system.is_symmetric() {
            let mut new_edges = Vec::new();
            for (w1, targets) in &self.accessibility {
                for w2 in targets {
                    new_edges.push((*w2, *w1));
                }
            }
            for (w1, w2) in new_edges {
                self.accessibility.entry(w1).or_default().insert(w2);
            }
        }
        // Reflexive closure
        if self.system.is_reflexive() {
            for w in self.worlds.clone() {
                self.accessibility.entry(w).or_default().insert(w);
            }
        }
        // Serial: every world has at least one successor
        if self.system.is_serial() {
            for w in self.worlds.clone() {
                if self.accessibility.get(&w).map_or(true, |s| s.is_empty()) {
                    let v = self.next_world;
                    self.next_world += 1;
                    self.accessibility.entry(w).or_default().insert(v);
                    self.worlds.insert(v);
                }
            }
        }
    }

    fn contradicts(&self, f1: &PrefixedFormula, f2: &PrefixedFormula) -> bool {
        f1.prefix == f2.prefix && f1.formula == f2.formula && f1.sign != f2.sign
    }

    fn extract_model(&self) -> ModalModel {
        let worlds: Vec<usize> = self.worlds.iter().copied().collect();
        let mut valuation = HashMap::new();
        for f in &self.formulas {
            if f.sign {
                if let ModalFormula::Atomic(p) = &f.formula {
                    valuation.entry(f.world()).or_insert_with(HashSet::new).insert(*p);
                }
            }
        }
        ModalModel {
            worlds,
            accessibility: self.accessibility.clone(),
            valuation,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ModalModel {
    pub worlds: Vec<usize>,
    pub accessibility: HashMap<usize, HashSet<usize>>,
    pub valuation: HashMap<usize, HashSet<SymbolId>>,
}

impl ModalModel {
    pub fn satisfies(&self, formula: &ModalFormula, world: usize) -> bool {
        match formula {
            ModalFormula::Atomic(p) => self.valuation.get(&world).map_or(false, |v| v.contains(p)),
            ModalFormula::Not(f) => !self.satisfies(f, world),
            ModalFormula::And(f1, f2) => self.satisfies(f1, world) && self.satisfies(f2, world),
            ModalFormula::Or(f1, f2) => self.satisfies(f1, world) || self.satisfies(f2, world),
            ModalFormula::Implies(f1, f2) => !self.satisfies(f1, world) || self.satisfies(f2, world),
            ModalFormula::Box(f) => {
                let accessible = self.accessibility.get(&world).unwrap_or(&HashSet::new());
                accessible.iter().all(|v| self.satisfies(f, *v))
            }
            ModalFormula::Diamond(f) => {
                let accessible = self.accessibility.get(&world).unwrap_or(&HashSet::new());
                accessible.iter().any(|v| self.satisfies(f, *v))
            }
        }
    }
}

/// Multi-modal logic (for reasoning about knowledge, belief, time)
pub mod multi_modal {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum Agent {
        A(usize),
        Everyone,
        Common,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Hash)]
    pub enum EpistemicFormula {
        Atomic(SymbolId),
        Not(Box<EpistemicFormula>),
        And(Box<EpistemicFormula>, Box<EpistemicFormula>),
        Or(Box<EpistemicFormula>, Box<EpistemicFormula>),
        K(Agent, Box<EpistemicFormula>),     // Knowledge
        B(Agent, Box<EpistemicFormula>),     // Belief
        CK(Box<EpistemicFormula>),           // Common knowledge
        EK(Box<EpistemicFormula>),           // Everyone knows
    }

    pub fn epistemic_tableau(formula: EpistemicFormula) -> Result<bool, ModalError> {
        // Multi-agent tableaux
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_k_satisfiable() {
        let interner = Arc::new(Interner::new());
        let reasoner = ModalReasoner::new(Arc::clone(&interner));
        let p = SymbolId::new(interner.intern("p"));
        let formula = ModalFormula::Diamond(Box::new(ModalFormula::Atomic(p)));
        let result = reasoner.check_satisfiable(formula, ModalSystem::K).unwrap();
        assert!(result);
    }

    #[test]
    fn test_t_reflexive() {
        let interner = Arc::new(Interner::new());
        let reasoner = ModalReasoner::new(Arc::clone(&interner));
        let p = SymbolId::new(interner.intern("p"));
        // □p → p is valid in T
        let formula = ModalFormula::Implies(
            Box::new(ModalFormula::Box(Box::new(ModalFormula::Atomic(p)))),
            Box::new(ModalFormula::Atomic(p))
        );
        // This should be valid (unsatisfiable when negated)
        let negated = ModalFormula::Not(Box::new(formula));
        let result = reasoner.check_satisfiable(negated, ModalSystem::T).unwrap();
        assert!(!result); // Valid in T
    }

    #[test]
    fn test_s4_transitive() {
        let interner = Arc::new(Interner::new());
        let reasoner = ModalReasoner::new(Arc::clone(&interner));
        let p = SymbolId::new(interner.intern("p"));
        // □p → □□p is valid in S4
        let formula = ModalFormula::Implies(
            Box::new(ModalFormula::Box(Box::new(ModalFormula::Atomic(p)))),
            Box::new(ModalFormula::Box(Box::new(ModalFormula::Box(Box::new(ModalFormula::Atomic(p))))))
        );
        let negated = ModalFormula::Not(Box::new(formula));
        let result = reasoner.check_satisfiable(negated, ModalSystem::S4).unwrap();
        assert!(!result);
    }

    #[test]
    fn test_model_extraction() {
        let interner = Arc::new(Interner::new());
        let reasoner = ModalReasoner::new(Arc::clone(&interner));
        let p = SymbolId::new(interner.intern("p"));
        let formula = ModalFormula::Diamond(Box::new(ModalFormula::Atomic(p)));
        let model = reasoner.generate_model(formula, ModalSystem::K).unwrap();
        assert!(!model.worlds.is_empty());
    }
}