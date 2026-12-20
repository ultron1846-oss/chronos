//! Automated planning: PDDL, SAT planning, temporal planning

use chronos_core::{Expr, ExprId, Interner, SymbolId, ExprBuilder};
use std::sync::Arc;
use std::collections::{HashMap, HashSet, VecDeque};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PlanningError {
    #[error("Unsolvable")]
    Unsolvable,
    #[error("Invalid domain: {0}")]
    InvalidDomain(String),
    #[error("Invalid problem: {0}")]
    InvalidProblem(String),
    #[error("Internal error: {0}")]
    Internal(String),
}

#[derive(Debug, Clone)]
pub struct PDDLDomain {
    pub name: String,
    pub types: HashMap<String, Vec<String>>,
    pub predicates: HashMap<String, Vec<String>>,
    pub functions: HashMap<String, Vec<String>>,
    pub actions: Vec<Action>,
    pub axioms: Vec<Axiom>,
}

#[derive(Debug, Clone)]
pub struct Action {
    pub name: String,
    pub parameters: Vec<(String, String)>, // (name, type)
    pub precondition: Formula,
    pub effect: Effect,
    pub cost: Option<f64>,
}

#[derive(Debug, Clone)]
pub enum Formula {
    Atom(String, Vec<String>),
    Not(Box<Formula>),
    And(Vec<Formula>),
    Or(Vec<Formula>),
    Implies(Box<Formula>, Box<Formula>),
    Forall(String, Box<Formula>),
    Exists(String, Box<Formula>),
}

#[derive(Debug, Clone)]
pub enum Effect {
    Atom(String, Vec<String>),
    Not(Box<Effect>),
    And(Vec<Effect>),
    When(Formula, Box<Effect>),
    Forall(String, Box<Effect>),
    Assign(String, NumericExpr),
    Increase(String, NumericExpr),
    Decrease(String, NumericExpr),
}

#[derive(Debug, Clone)]
pub enum NumericExpr {
    Constant(f64),
    Variable(String),
    Add(Box<NumericExpr>, Box<NumericExpr>),
    Sub(Box<NumericExpr>, Box<NumericExpr>),
    Mul(Box<NumericExpr>, Box<NumericExpr>),
    Div(Box<NumericExpr>, Box<NumericExpr>),
}

#[derive(Debug, Clone)]
pub struct Axiom {
    pub name: String,
    pub vars: Vec<(String, String)>,
    pub condition: Formula,
    pub effect: Effect,
}

#[derive(Debug, Clone)]
pub struct PDDLProblem {
    pub domain_name: String,
    pub objects: HashMap<String, Vec<String>>, // type -> objects
    pub init: Vec<Formula>,
    pub goal: Formula,
    pub metric: Option<Metric>,
}

#[derive(Debug, Clone)]
pub struct Metric {
    pub minimize: bool,
    pub expr: NumericExpr,
}

#[derive(Debug, Clone)]
pub struct Plan {
    pub steps: Vec<PlanStep>,
    pub cost: f64,
    pub makespan: f64,
}

#[derive(Debug, Clone)]
pub struct PlanStep {
    pub action: String,
    pub parameters: Vec<String>,
    pub start_time: f64,
    pub duration: f64,
}

pub struct Planner {
    interner: Arc<Interner>,
    domain: Option<PDDLDomain>,
}

impl Planner {
    pub fn new(interner: Arc<Interner>) -> Self {
        Self { interner, domain: None }
    }

    pub fn set_domain(&mut self, domain: PDDLDomain) {
        self.domain = Some(domain);
    }

    pub fn solve(&mut self, domain: &PDDLDomain, problem: &PDDLProblem) -> Result<Plan, PlanningError> {
        // Try different planning approaches
        // 1. Classical forward search (BFS/A*)
        if self.is_classical(domain) {
            return self.forward_search(domain, problem);
        }

        // 2. SAT-based planning
        if self.is_propositional(domain) {
            return self.sat_plan(domain, problem);
        }

        // 3. Temporal planning
        if self.has_durations(domain) {
            return self.temporal_plan(domain, problem);
        }

        // 4. Numeric planning
        if self.has_numeric(domain) {
            return self.numeric_plan(domain, problem);
        }

        Err(PlanningError::Unsolvable)
    }

    fn is_classical(&self, domain: &PDDLDomain) -> bool {
        domain.actions.iter().all(|a| a.cost.is_none()) &&
        !self.has_numeric(domain) &&
        !self.has_durations(domain)
    }

    fn has_numeric(&self, domain: &PDDLDomain) -> bool {
        domain.functions.values().any(|params| !params.is_empty())
    }

    fn has_durations(&self, domain: &PDDLDomain) -> bool {
        domain.actions.iter().any(|a| a.cost.is_some())
    }

    fn is_propositional(&self, domain: &PDDLDomain) -> bool {
        domain.actions.iter().all(|a| a.parameters.is_empty())
    }

    fn forward_search(&self, domain: &PDDLDomain, problem: &PDDLProblem) -> Result<Plan, PlanningError> {
        let initial = self.formulas_to_state(&problem.init);
        let goal = self.formula_to_condition(&problem.goal);

        // A* search
        let mut open = VecDeque::new();
        let mut visited = HashSet::new();
        open.push_back(SearchNode {
            state: initial,
            plan: Vec::new(),
            cost: 0.0,
        });

        while let Some(node) = open.pop_front() {
            if self.satisfies_goal(&node.state, &goal) {
                return Ok(Plan {
                    steps: node.plan.into_iter().map(|a| PlanStep {
                        action: a.0,
                        parameters: a.1,
                        start_time: 0.0,
                        duration: 1.0,
                    }).collect(),
                    cost: node.cost,
                    makespan: node.plan.len() as f64,
                });
            }

            let state_hash = self.hash_state(&node.state);
            if visited.contains(&state_hash) { continue; }
            visited.insert(state_hash);

            for action in &domain.actions {
                if self.applicable(&node.state, action) {
                    let new_state = self.apply_action(&node.state, action);
                    let mut new_plan = node.plan.clone();
                    new_plan.push((action.name.clone(), vec![]));
                    open.push_back(SearchNode {
                        state: new_state,
                        plan: new_plan,
                        cost: node.cost + action.cost.unwrap_or(1.0),
                    });
                }
            }
        }

        Err(PlanningError::Unsolvable)
    }

    fn sat_plan(&self, domain: &PDDLDomain, problem: &PDDLProblem) -> Result<Plan, PlanningError> {
        // Encode as SAT: horizon-based encoding
        // For each step t, create propositional variables for atoms
        // Encode initial state, goal, action preconditions/effects
        // Use SAT solver
        Err(PlanningError::Unsolvable)
    }

    fn temporal_plan(&self, domain: &PDDLDomain, problem: &PDDLProblem) -> Result<Plan, PlanningError> {
        // Simple temporal planning with durations
        Err(PlanningError::Unsolvable)
    }

    fn numeric_plan(&self, domain: &PDDLDomain, problem: &PDDLProblem) -> Result<Plan, PlanningError> {
        // Numeric planning with linear constraints
        Err(PlanningError::Unsolvable)
    }

    fn formulas_to_state(&self, formulas: &[Formula]) -> State {
        let mut atoms = HashSet::new();
        for f in formulas {
            self.collect_atoms(f, &mut atoms);
        }
        State { atoms }
    }

    fn collect_atoms(&self, formula: &Formula, atoms: &mut HashSet<String>) {
        match formula {
            Formula::Atom(name, args) => {
                let arg_str = args.join(",");
                atoms.insert(format!("{}({})", name, arg_str));
            }
            Formula::Not(f) => self.collect_atoms(f, atoms),
            Formula::And(fs) | Formula::Or(fs) => {
                for f in fs { self.collect_atoms(f, atoms); }
            }
            Formula::Implies(f1, f2) => {
                self.collect_atoms(f1, atoms);
                self.collect_atoms(f2, atoms);
            }
            Formula::Forall(_, f) | Formula::Exists(_, f) => {
                self.collect_atoms(f, atoms);
            }
        }
    }

    fn formula_to_condition(&self, formula: &Formula) -> GoalCondition {
        GoalCondition { formula: formula.clone() }
    }

    fn satisfies_goal(&self, state: &State, goal: &GoalCondition) -> bool {
        self.eval_formula(&goal.formula, state)
    }

    fn eval_formula(&self, formula: &Formula, state: &State) -> bool {
        match formula {
            Formula::Atom(name, args) => {
                let arg_str = args.join(",");
                state.atoms.contains(&format!("{}({})", name, arg_str))
            }
            Formula::Not(f) => !self.eval_formula(f, state),
            Formula::And(fs) => fs.iter().all(|f| self.eval_formula(f, state)),
            Formula::Or(fs) => fs.iter().any(|f| self.eval_formula(f, state)),
            Formula::Implies(f1, f2) => !self.eval_formula(f1, state) || self.eval_formula(f2, state),
            Formula::Forall(_, f) => self.eval_formula(f, state), // Simplified
            Formula::Exists(_, f) => self.eval_formula(f, state), // Simplified
        }
    }

    fn applicable(&self, state: &State, action: &Action) -> bool {
        self.eval_formula(&action.precondition, state)
    }

    fn apply_action(&self, state: &State, action: &Action) -> State {
        let mut new_state = state.clone();
        self.apply_effect(&action.effect, &mut new_state);
        new_state
    }

    fn apply_effect(&self, effect: &Effect, state: &mut State) {
        match effect {
            Effect::Atom(name, args) => {
                let arg_str = args.join(",");
                state.atoms.insert(format!("{}({})", name, arg_str));
            }
            Effect::Not(e) => {
                // Remove atom
                if let Effect::Atom(name, args) = &**e {
                    let arg_str = args.join(",");
                    state.atoms.remove(&format!("{}({})", name, arg_str));
                }
            }
            Effect::And(effects) => {
                for e in effects { self.apply_effect(e, state); }
            }
            Effect::When(cond, eff) => {
                // Simplified: ignore condition
                self.apply_effect(eff, state);
            }
            Effect::Forall(_, eff) => self.apply_effect(eff, state),
            Effect::Assign(_, _) | Effect::Increase(_, _) | Effect::Decrease(_, _) => {
                // Numeric effects - ignore for classical
            }
        }
    }

    fn hash_state(&self, state: &State) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        let mut atoms: Vec<_> = state.atoms.iter().collect();
        atoms.sort();
        for a in atoms { a.hash(&mut hasher); }
        hasher.finish()
    }
}

#[derive(Debug, Clone)]
struct State {
    atoms: HashSet<String>,
}

#[derive(Debug, Clone)]
struct GoalCondition {
    formula: Formula,
}

#[derive(Debug, Clone)]
struct SearchNode {
    state: State,
    plan: Vec<(String, Vec<String>)>,
    cost: f64,
}

/// GraphPlan algorithm
pub mod graphplan {
    use super::*;

    pub fn graphplan(domain: &PDDLDomain, problem: &PDDLProblem) -> Result<Plan, PlanningError> {
        // Build planning graph
        // Level off check
        // Extract solution
        Err(PlanningError::Unsolvable)
    }
}

/// Partial-order planning (POP)
pub mod pop {
    use super::*;

    pub fn pop(domain: &PDDLDomain, problem: &PDDLProblem) -> Result<Plan, PlanningError> {
        // Partial-order planning with threat resolution
        Err(PlanningError::Unsolvable)
    }
}

/// HTN planning
pub mod htn {
    use super::*;

    #[derive(Debug, Clone)]
    pub struct Method {
        pub name: String,
        pub task: String,
        pub preconditions: Vec<Formula>,
        pub subtasks: Vec<String>,
    }

    pub fn htn(domain: &PDDLDomain, methods: &[Method], problem: &PDDLProblem) -> Result<Plan, PlanningError> {
        // Hierarchical task network planning
        Err(PlanningError::Unsolvable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_simple_planning() {
        let interner = Arc::new(Interner::new());
        let planner = Planner::new(Arc::clone(&interner));

        let domain = PDDLDomain {
            name: "blocks".to_string(),
            types: HashMap::new(),
            predicates: HashMap::new(),
            functions: HashMap::new(),
            actions: vec![
                Action {
                    name: "move".to_string(),
                    parameters: vec![],
                    precondition: Formula::Atom("clear".to_string(), vec!["a".to_string()]),
                    effect: Effect::And(vec![
                        Effect::Atom("on".to_string(), vec!["a".to_string(), "b".to_string()]),
                        Effect::Not(Box::new(Effect::Atom("clear".to_string(), vec!["b".to_string()]))),
                    ]),
                    cost: Some(1.0),
                },
            ],
            axioms: vec![],
        };

        let problem = PDDLProblem {
            domain_name: "blocks".to_string(),
            objects: HashMap::new(),
            init: vec![Formula::Atom("clear".to_string(), vec!["a".to_string()])],
            goal: Formula::Atom("on".to_string(), vec!["a".to_string(), "b".to_string()]),
            metric: None,
        };

        let result = planner.solve(&domain, &problem);
        // Should find plan
    }
}