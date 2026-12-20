//! Logic and model checking for Chronos symbolic AI
//!
//! Implements a suite of logical reasoning systems:
//! - SAT: Boolean satisfiability (CDCL solver)
//! - FOL: First-order logic (resolution + unification)
//! - Temporal: LTL/CTL model checking (Kripke structures)
//! - Modal: K/T/S4/S5 modal logics (possible worlds)
//! - Description: DL reasoning (OWL-style ontologies)
//! - Planning: PDDL-style classical planning (STRIPS)
//! - Verification: Bounded model checking (BMC)
//!
//! Joke: Logic is just math where you're not allowed to use numbers.
//! (Okay, that's not true, but it sounds deep at 3 AM.)

pub mod fol;
pub mod temporal;
pub mod modal;
pub mod description;
pub mod planning;
pub mod verification;
pub mod sat;

use chronos_core::{Expr, ExprId, Interner, SymbolId};
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LogicError {
    #[error("Unsatisfiable")]
    Unsatisfiable,
    #[error("Invalid formula: {0}")]
    InvalidFormula(String),
    #[error("Model checking failed: {0}")]
    ModelCheckingFailed(String),
    #[error("Internal error: {0}")]
    Internal(String),
}

/// Main logic engine orchestrating all reasoning systems
pub struct LogicEngine {
    interner: Arc<Interner>,
    sat_solver: sat::SATSolver,
    fol_engine: fol::FOLEngine,
    temporal_checker: temporal::TemporalChecker,
    modal_reasoner: modal::ModalReasoner,
    dl_reasoner: description::DLReasoner,
    planner: planning::Planner,
    verifier: verification::Verifier,
}

impl LogicEngine {
    pub fn new(interner: Arc<Interner>) -> Self {
        let sat_solver = sat::SATSolver::new();
        let fol_engine = fol::FOLEngine::new(Arc::clone(&interner));
        let temporal_checker = temporal::TemporalChecker::new(Arc::clone(&interner));
        let modal_reasoner = modal::ModalReasoner::new(Arc::clone(&interner));
        let dl_reasoner = description::DLReasoner::new(Arc::clone(&interner));
        let planner = planning::Planner::new(Arc::clone(&interner));
        let verifier = verification::Verifier::new(Arc::clone(&interner));

        Self {
            interner,
            sat_solver,
            fol_engine,
            temporal_checker,
            modal_reasoner,
            dl_reasoner,
            planner,
            verifier,
        }
    }

    // SAT solving
    pub fn sat_solve(&mut self, formula: ExprId) -> Result<sat::SATResult, LogicError> {
        self.sat_solver.solve(formula)
    }

    // FOL reasoning
    pub fn fol_prove(&mut self, goal: ExprId, premises: &[ExprId]) -> Result<fol::ProofResult, LogicError> {
        self.fol_engine.prove(goal, premises)
    }

    pub fn fol_model_find(&mut self, formula: ExprId, domain_size: usize) -> Result<fol::Model, LogicError> {
        self.fol_engine.find_model(formula, domain_size)
    }

    // Temporal logic (LTL/CTL)
    pub fn ltl_check(&mut self, formula: ExprId, model: &temporal::KripkeModel) -> Result<temporal::CheckResult, LogicError> {
        self.temporal_checker.check_ltl(formula, model)
    }

    pub fn ctl_check(&mut self, formula: ExprId, model: &temporal::KripkeModel) -> Result<temporal::CheckResult, LogicError> {
        self.temporal_checker.check_ctl(formula, model)
    }

    // Modal logic
    pub fn modal_satisfiable(&mut self, formula: ExprId, system: modal::ModalSystem) -> Result<bool, LogicError> {
        self.modal_reasoner.check_satisfiable(formula, system)
    }

    // Description logic
    pub fn dl_subsumption(&mut self, c: ExprId, d: ExprId) -> Result<bool, LogicError> {
        self.dl_reasoner.subsumption(c, d)
    }

    pub fn dl_instance(&mut self, individual: ExprId, concept: ExprId) -> Result<bool, LogicError> {
        self.dl_reasoner.instance(individual, concept)
    }

    // Planning
    pub fn plan(&mut self, domain: &planning::PDDLDomain, problem: &planning::PDDLProblem) -> Result<planning::Plan, LogicError> {
        self.planner.solve(domain, problem)
    }

    // Verification
    pub fn bmc_check(&mut self, system: &verification::TransitionSystem, property: ExprId, bound: usize) -> Result<verification::BMCResult, LogicError> {
        self.verifier.bmc(system, property, bound)
    }

    pub fn k_induction(&mut self, system: &verification::TransitionSystem, property: ExprId, k: usize) -> Result<verification::InductionResult, LogicError> {
        self.verifier.k_induction(system, property, k)
    }

    pub fn ic3_check(&mut self, system: &verification::TransitionSystem, property: ExprId) -> Result<verification::IC3Result, LogicError> {
        self.verifier.ic3(system, property)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_logic_engine_creation() {
        let interner = Arc::new(Interner::new());
        let engine = LogicEngine::new(interner);
    }
}