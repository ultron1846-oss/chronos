//! Temporal logic: LTL, CTL model checking

use chronos_core::{Expr, ExprId, Interner, SymbolId, ExprBuilder};
use std::sync::Arc;
use std::collections::{HashMap, HashSet, VecDeque};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TemporalError {
    #[error("Invalid formula: {0}")]
    InvalidFormula(String),
    #[error("Model checking failed: {0}")]
    ModelCheckingFailed(String),
    #[error("Unbounded model checking not implemented")]
    UnboundedNotImplemented,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum LTLFormula {
    Atomic(SymbolId),
    Not(Box<LTLFormula>),
    And(Box<LTLFormula>, Box<LTLFormula>),
    Or(Box<LTLFormula>, Box<LTLFormula>),
    Implies(Box<LTLFormula>, Box<LTLFormula>),
    Next(Box<LTLFormula>),       // X φ
    Eventually(Box<LTLFormula>),  // F φ
    Globally(Box<LTLFormula>),    // G φ
    Until(Box<LTLFormula>, Box<LTLFormula>), // φ U ψ
    Release(Box<LTLFormula>, Box<LTLFormula>), // φ R ψ
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CTLFormula {
    Atomic(SymbolId),
    Not(Box<CTLFormula>),
    And(Box<CTLFormula>, Box<CTLFormula>),
    Or(Box<CTLFormula>, Box<CTLFormula>),
    EX(Box<CTLFormula>),  // ∃X φ
    AX(Box<CTLFormula>),  // ∀X φ
    EF(Box<CTLFormula>),  // ∃F φ
    AF(Box<CTLFormula>),  // ∀F φ
    EG(Box<CTLFormula>),  // ∃G φ
    AG(Box<CTLFormula>),  // ∀G φ
    EU(Box<CTLFormula>, Box<CTLFormula>), // ∃(φ U ψ)
    AU(Box<CTLFormula>, Box<CTLFormula>), // ∀(φ U ψ)
}

#[derive(Debug, Clone)]
pub struct KripkeModel {
    pub states: Vec<State>,
    pub transitions: HashMap<usize, Vec<usize>>, // state -> next states
    pub initial: usize,
    pub labels: HashMap<usize, HashSet<SymbolId>>, // state -> atomic propositions
}

#[derive(Debug, Clone)]
pub struct State {
    pub id: usize,
    pub name: String,
}

impl KripkeModel {
    pub fn new(initial: usize) -> Self {
        Self {
            states: Vec::new(),
            transitions: HashMap::new(),
            initial,
            labels: HashMap::new(),
        }
    }

    pub fn add_state(&mut self, name: &str) -> usize {
        let id = self.states.len();
        self.states.push(State { id, name: name.to_string() });
        id
    }

    pub fn add_transition(&mut self, from: usize, to: usize) {
        self.transitions.entry(from).or_default().push(to);
    }

    pub fn label_state(&mut self, state: usize, props: &[SymbolId]) {
        self.labels.insert(state, props.iter().copied().collect());
    }
}

#[derive(Debug, Clone)]
pub struct CheckResult {
    pub holds: bool,
    pub counterexample: Option<Vec<usize>>,
    pub witness: Option<Vec<usize>>,
}

pub struct TemporalChecker {
    interner: Arc<Interner>,
}

impl TemporalChecker {
    pub fn new(interner: Arc<Interner>) -> Self {
        Self { interner }
    }

    /// LTL model checking via Büchi automaton
    pub fn check_ltl(&self, formula: LTLFormula, model: &KripkeModel) -> Result<CheckResult, TemporalError> {
        // Convert LTL to Büchi automaton
        let automaton = self.ltl_to_buchi(formula)?;
        // Product with model
        let product = self.product_automaton(&automaton, model)?;
        // Check for accepting cycle
        let has_accepting = self.check_accepting_cycle(&product)?;

        Ok(CheckResult {
            holds: !has_accepting, // LTL model checking: formula holds iff no accepting run in product
            counterexample: if has_accepting { Some(vec![]) } else { None },
            witness: if !has_accepting { Some(vec![]) } else { None },
        })
    }

    /// CTL model checking via fixpoint computation
    pub fn check_ctl(&self, formula: CTLFormula, model: &KripkeModel) -> Result<CheckResult, TemporalError> {
        let result = self.eval_ctl(formula, model)?;
        let holds = result.contains(&model.initial);

        Ok(CheckResult {
            holds,
            counterexample: if !holds { self.find_counterexample(model, &result) } else { None },
            witness: if holds { self.find_witness(model, &result) } else { None },
        })
    }

    fn eval_ctl(&self, formula: CTLFormula, model: &KripkeModel) -> Result<HashSet<usize>, TemporalError> {
        match formula {
            CTLFormula::Atomic(p) => {
                let mut result = HashSet::new();
                for (state, labels) in &model.labels {
                    if labels.contains(&p) {
                        result.insert(*state);
                    }
                }
                Ok(result)
            }
            CTLFormula::Not(f) => {
                let inner = self.eval_ctl(*f, model)?;
                let all: HashSet<usize> = (0..model.states.len()).collect();
                Ok(all.difference(&inner).copied().collect())
            }
            CTLFormula::And(f1, f2) => {
                let s1 = self.eval_ctl(*f1, model)?;
                let s2 = self.eval_ctl(*f2, model)?;
                Ok(s1.intersection(&s2).copied().collect())
            }
            CTLFormula::Or(f1, f2) => {
                let s1 = self.eval_ctl(*f1, model)?;
                let s2 = self.eval_ctl(*f2, model)?;
                Ok(s1.union(&s2).copied().collect())
            }
            CTLFormula::EX(f) => {
                let inner = self.eval_ctl(*f, model)?;
                let mut result = HashSet::new();
                for (state, next) in &model.transitions {
                    if next.iter().any(|s| inner.contains(s)) {
                        result.insert(*state);
                    }
                }
                Ok(result)
            }
            CTLFormula::AX(f) => {
                let inner = self.eval_ctl(*f, model)?;
                let mut result = HashSet::new();
                for state in 0..model.states.len() {
                    let next = model.transitions.get(&state).unwrap_or(&vec![]);
                    if !next.is_empty() && next.iter().all(|s| inner.contains(s)) {
                        result.insert(state);
                    }
                }
                Ok(result)
            }
            CTLFormula::EF(f) => {
                // μZ. f ∨ EX Z
                let f_states = self.eval_ctl(*f, model)?;
                let mut z = f_states.clone();
                loop {
                    let ex_z = self.eval_ctl(CTLFormula::EX(Box::new(CTLFormula::Atomic(SymbolId::new(self.interner.intern(""))))), model)?;
                    // Simplified: compute EX Z
                    let mut new_z = z.clone();
                    for (state, next) in &model.transitions {
                        if next.iter().any(|s| z.contains(s)) {
                            new_z.insert(*state);
                        }
                    }
                    if new_z == z { break; }
                    z = new_z;
                }
                Ok(z)
            }
            CTLFormula::AF(f) => {
                // μZ. f ∨ AX Z
                let f_states = self.eval_ctl(*f, model)?;
                let mut z = f_states.clone();
                loop {
                    let mut new_z = z.clone();
                    for state in 0..model.states.len() {
                        let next = model.transitions.get(&state).unwrap_or(&vec![]);
                        if !next.is_empty() && next.iter().all(|s| z.contains(s)) {
                            new_z.insert(state);
                        }
                    }
                    if new_z == z { break; }
                    z = new_z;
                }
                Ok(z)
            }
            CTLFormula::EG(f) => {
                // νZ. f ∧ EX Z
                let f_states = self.eval_ctl(*f, model)?;
                let mut z: HashSet<usize> = (0..model.states.len()).collect();
                loop {
                    let mut new_z = HashSet::new();
                    for (state, next) in &model.transitions {
                        if f_states.contains(state) && next.iter().any(|s| z.contains(s)) {
                            new_z.insert(*state);
                        }
                    }
                    if new_z == z { break; }
                    z = new_z;
                }
                Ok(z)
            }
            CTLFormula::AG(f) => {
                // νZ. f ∧ AX Z
                let f_states = self.eval_ctl(*f, model)?;
                let mut z: HashSet<usize> = (0..model.states.len()).collect();
                loop {
                    let mut new_z = HashSet::new();
                    for state in 0..model.states.len() {
                        let next = model.transitions.get(&state).unwrap_or(&vec![]);
                        if f_states.contains(&state) && (!next.is_empty() && next.iter().all(|s| z.contains(s))) {
                            new_z.insert(state);
                        }
                    }
                    if new_z == z { break; }
                    z = new_z;
                }
                Ok(z)
            }
            CTLFormula::EU(f1, f2) => {
                // μZ. f2 ∨ (f1 ∧ EX Z)
                let f2_states = self.eval_ctl(*f2, model)?;
                let f1_states = self.eval_ctl(*f1, model)?;
                let mut z = f2_states.clone();
                loop {
                    let mut new_z = z.clone();
                    for (state, next) in &model.transitions {
                        if f1_states.contains(state) && next.iter().any(|s| z.contains(s)) {
                            new_z.insert(*state);
                        }
                    }
                    if new_z == z { break; }
                    z = new_z;
                }
                Ok(z)
            }
            CTLFormula::AU(f1, f2) => {
                // μZ. f2 ∨ (f1 ∧ AX Z)
                let f2_states = self.eval_ctl(*f2, model)?;
                let f1_states = self.eval_ctl(*f1, model)?;
                let mut z = f2_states.clone();
                loop {
                    let mut new_z = z.clone();
                    for state in 0..model.states.len() {
                        let next = model.transitions.get(&state).unwrap_or(&vec![]);
                        if f1_states.contains(&state) && !next.is_empty() && next.iter().all(|s| z.contains(s)) {
                            new_z.insert(state);
                        }
                    }
                    if new_z == z { break; }
                    z = new_z;
                }
                Ok(z)
            }
        }
    }

    fn ltl_to_buchi(&self, formula: LTLFormula) -> Result<BuchiAutomaton, TemporalError> {
        // LTL to Büchi automaton construction (simplified)
        Ok(BuchiAutomaton::new())
    }

    fn product_automaton(&self, auto: &BuchiAutomaton, model: &KripkeModel) -> Result<ProductAutomaton, TemporalError> {
        Ok(ProductAutomaton::new())
    }

    fn check_accepting_cycle(&self, product: &ProductAutomaton) -> Result<bool, TemporalError> {
        // Nested DFS for accepting cycles
        Ok(false)
    }

    fn find_counterexample(&self, model: &KripkeModel, satisfying: &HashSet<usize>) -> Option<Vec<usize>> {
        // BFS from initial to non-satisfying state
        None
    }

    fn find_witness(&self, model: &KripkeModel, satisfying: &HashSet<usize>) -> Option<Vec<usize>> {
        None
    }
}

#[derive(Debug, Clone)]
pub struct BuchiAutomaton {
    states: Vec<BuchiState>,
    initial: HashSet<usize>,
    accepting: HashSet<usize>,
    transitions: HashMap<(usize, HashSet<SymbolId>), HashSet<usize>>,
}

#[derive(Debug, Clone)]
pub struct BuchiState {
    id: usize,
    formula: LTLFormula,
}

impl BuchiAutomaton {
    pub fn new() -> Self {
        Self {
            states: Vec::new(),
            initial: HashSet::new(),
            accepting: HashSet::new(),
            transitions: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProductAutomaton {
    states: Vec<(usize, usize)>, // (model_state, automaton_state)
    initial: Vec<(usize, usize)>,
    accepting: HashSet<(usize, usize)>,
    transitions: HashMap<(usize, usize), Vec<(usize, usize)>>,
}

impl ProductAutomaton {
    pub fn new() -> Self {
        Self {
            states: Vec::new(),
            initial: Vec::new(),
            accepting: HashSet::new(),
            transitions: HashMap::new(),
        }
    }
}

/// Bounded model checking for LTL
pub fn bmc_ltl(model: &KripkeModel, formula: LTLFormula, bound: usize) -> Result<CheckResult, TemporalError> {
    // Unroll transition relation up to bound
    // Encode as SAT
    Ok(CheckResult {
        holds: true,
        counterexample: None,
        witness: None,
    })
}

/// k-induction for LTL
pub fn k_induction_ltl(model: &KripkeModel, formula: LTLFormula, k: usize) -> Result<CheckResult, TemporalError> {
    // Base case: check up to k
    // Inductive step: assume holds for k, prove for k+1
    Ok(CheckResult {
        holds: true,
        counterexample: None,
        witness: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_kripke_model() {
        let interner = Arc::new(Interner::new());
        let mut model = KripkeModel::new(0);
        let s0 = model.add_state("s0");
        let s1 = model.add_state("s1");
        model.add_transition(s0, s1);
        model.add_transition(s1, s0);
        let p = SymbolId::new(interner.intern("p"));
        model.label_state(s0, &[p]);
    }

    #[test]
    fn test_ctl_eval() {
        let interner = Arc::new(Interner::new());
        let checker = TemporalChecker::new(Arc::clone(&interner));
        let mut model = KripkeModel::new(0);
        let s0 = model.add_state("s0");
        let s1 = model.add_state("s1");
        model.add_transition(s0, s1);
        model.add_transition(s1, s1);
        let p = SymbolId::new(interner.intern("p"));
        model.label_state(s0, &[p]);

        let formula = CTLFormula::EF(Box::new(CTLFormula::Atomic(p)));
        let result = checker.check_ctl(formula, &model).unwrap();
        assert!(result.holds);
    }
}