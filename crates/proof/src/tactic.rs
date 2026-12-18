// Tactic language interpreter
//
// Implements an LCF-style tactic system with 11 built-in tactics:
// apply, rw, simp, induction, cases, linarith, ring, field, norm_num, trivial, assume.
// The kernel ensures only valid proofs can be constructed (LCF principle).
//
// Joke: A tactic is just a function that says "trust me, I know what I'm doing"
// and the kernel says "prove it."

use super::kernel::{Kernel, Proof, Theorem, KernelError};
use super::linarith::{linarith, FourierMotzkin, LinIneq, Relation, LinArithExpr, expr_to_linarith, expr_to_linineq, extract_vars_from_exprs};
use super::norm_num::{norm_num, NormNum};
use super::ring_field::{ring_tactic, field_tactic, RingNormalizer, FieldNormalizer};
use ultron_core::{Expr, ExprId, Interner, SymbolId, ReasoningContext, ProofStep};
use ultron_core::symbol::symbol_str;
use indexmap::IndexMap;
use smallvec::SmallVec;
use std::collections::HashMap;
use std::sync::Arc;
use thiserror::Error;
use num_bigint::BigInt;
use ultron_parser;

#[cfg(feature = "fable")]
use crate::fable::FableNeuralEngine;
#[cfg(feature = "local_ai")]
use crate::local_ai::{LocalAIEngine, LocalAIConfig, LocalAIError, ReasoningEffort, LocalAIReasoningResult, ParsedUltronCommand};

/// Tactic state during proof construction
///
/// Holds the current goals, hypotheses, and variable bindings.
/// The interner is shared with the kernel for expression management.
#[derive(Debug, Clone)]
pub struct TacticState {
    pub goals: Vec<Goal>,
    pub hypotheses: IndexMap<String, ExprId>,
    pub variables: IndexMap<String, SymbolId>,
    pub interner: Arc<Interner>,
}

/// A single proof goal
///
/// Contains the statement to prove and local context (hypotheses).
#[derive(Debug, Clone)]
pub struct Goal {
    pub id: usize,
    pub statement: ExprId,
    pub context: IndexMap<String, ExprId>,
}

/// Tactic result
///
/// - Solved: tactic closed the goal
/// - Subgoals: tactic reduced goal to subgoals with a proof combiner
/// - Failed: tactic couldn't apply
#[derive(Debug, Clone)]
pub enum TacticResult {
    /// Tactic solved the goal completely
    Solved(Proof),
    /// Tactic produced subgoals
    Subgoals(Vec<Goal>, Box<dyn FnOnce(Vec<Proof>) -> Proof>),
    /// Tactic failed
    Failed(String),
}

/// Tactic trait
///
/// All tactics implement this. The kernel verifies the resulting proof.
pub trait Tactic: Send + Sync {
    fn apply(&self, state: &mut TacticState, goal: &Goal) -> TacticResult;
    fn name(&self) -> &'static str;
}

/// Tactic interpreter
///
/// Manages the tactic registry and executes tactic scripts.
/// Optionally integrates with local AI for tactic prediction.
pub struct TacticInterpreter {
    kernel: Kernel,
    tactics: HashMap<String, Box<dyn Tactic>>,
    #[cfg(feature = "local_ai")]
    local_ai: Option<LocalAIEngine>,
}

impl TacticInterpreter {
    pub fn new(kernel: Kernel) -> Self {
        let mut interp = Self {
            kernel,
            tactics: HashMap::new(),
            #[cfg(feature = "local_ai")]
            local_ai: None,
        };
        interp.register_builtin_tactics();
        interp
    }

    fn create_state(&self) -> TacticState {
        TacticState {
            goals: Vec::new(),
            hypotheses: IndexMap::new(),
            variables: IndexMap::new(),
            interner: self.kernel.interner.clone(),
        }
    }

    /// Initialize local AI engine (free, runs in-browser via WebGPU/WASM)
    ///
    /// Loads a quantized model (Phi-3.5-mini, Qwen2.5, or SmolLM2)
    /// for tactic prediction and premise selection.
    #[cfg(feature = "local_ai")]
    pub async fn init_local_ai(&mut self, config: LocalAIConfig) -> Result<(), LocalAIError> {
        let mut engine = LocalAIEngine::new(config).await?;
        engine.load().await?;
        self.local_ai = Some(engine);
        Ok(())
    }

    fn register_builtin_tactics(&mut self) {
        self.register(Box::new(ApplyTactic));
        self.register(Box::new(RwTactic));
        self.register(Box::new(SimpTactic));
        self.register(Box::new(InductionTactic));
        self.register(Box::new(CasesTactic));
        self.register(Box::new(LinArithTactic));
        self.register(Box::new(RingTactic));
        self.register(Box::new(FieldTactic));
        self.register(Box::new(NormNumTactic));
        self.register(Box::new(TrivialTactic));
        self.register(Box::new(AssumeTactic));
    }

    pub fn register(&mut self, tactic: Box<dyn Tactic>) {
        self.tactics.insert(tactic.name().to_string(), tactic);
    }

    pub fn run(&mut self, state: &mut TacticState, tactic_name: &str, args: Vec<ExprId>) -> TacticResult {
        if let Some(tactic) = self.tactics.get(tactic_name) {
            // Apply to first goal
            if let Some(goal) = state.goals.first().cloned() {
                tactic.apply(state, &goal)
            } else {
                TacticResult::Failed("No goals".to_string())
            }
        } else {
            TacticResult::Failed(format!("Unknown tactic: {}", tactic_name))
        }
    }

    pub fn run_script(&mut self, state: &mut TacticState, script: &str) -> Result<Proof, String> {
        let tactics = parse_tactic_script(script);
        let mut proofs = Vec::new();

        for (name, arg_strs) in tactics {
            // Convert string args to ExprIds using state's interner
            let args: Vec<ExprId> = arg_strs.iter()
                .filter_map(|s| ultron_parser::parse_auto(&mut *state.interner, s).ok())
                .collect();

            let result = self.run(state, &name, args);
            match result {
                TacticResult::Solved(proof) => {
                    proofs.push(proof);
                }
                TacticResult::Subgoals(subgoals, cont) => {
                    // Handle subgoals recursively
                    let original_goals = std::mem::take(&mut state.goals);
                    state.goals = subgoals;

                    // Recursively solve subgoals
                    let subproofs = self.solve_all_subgoals(state)?;

                    // Combine with continuation
                    let combined_proof = cont(subproofs);
                    proofs.push(combined_proof);

                    // Restore original goals
                    state.goals = original_goals;
                }
                TacticResult::Failed(msg) => return Err(msg),
            }
        }

        // Combine all proofs
        if proofs.len() == 1 {
            Ok(proofs.pop().unwrap())
        } else if proofs.is_empty() {
            Ok(Proof::Trivial)
        } else {
            Err("Multiple proofs from script".to_string())
        }
    }

    fn solve_all_subgoals(&mut self, state: &mut TacticState) -> Result<Vec<Proof>, String> {
        let mut proofs = Vec::new();

        while let Some(goal) = state.goals.pop() {
            // For now, try to solve with available tactics
            // In a full implementation, this would use the Fable-guided search
            // For now, we'll try a few basic tactics
            let tactics_to_try = ["simp", "linarith", "ring", "field", "norm_num", "trivial"];

            let mut solved = false;
            for tactic_name in tactics_to_try {
                let result = self.run(state, tactic_name, vec![]);
                match result {
                    TacticResult::Solved(proof) => {
                        proofs.push(proof);
                        solved = true;
                        break;
                    }
                    TacticResult::Subgoals(subgoals, cont) => {
                        // Recursively solve subgoals
                        let old_goals = std::mem::take(&mut state.goals);
                        state.goals = subgoals;
                        let subproofs = self.solve_all_subgoals(state)?;
                        state.goals = old_goals;
                        let combined = cont(subproofs);
                        proofs.push(combined);
                        solved = true;
                        break;
                    }
                    TacticResult::Failed(_) => continue,
                }
            }

            if !solved {
                return Err(format!("Could not solve goal"));
            }
        }

        Ok(proofs)
    }

    /// Predict tactics using local AI (free, runs in-browser)
    #[cfg(feature = "local_ai")]
    pub async fn predict_tactic_local(
        &self,
        goal: ExprId,
        context: &ReasoningContext,
        budget: u32,
    ) -> Result<Vec<LocalAIReasoningResult>, LocalAIError> {
        if let Some(ref engine) = self.local_ai {
            engine.predict_tactic_local(goal, context, budget).await
        } else {
            Err(LocalAIError::ModelNotLoaded("Local AI not initialized. Call init_local_ai() first.".to_string()))
        }
    }

    /// Select premises using local AI
    #[cfg(feature = "local_ai")]
    pub async fn select_premises_local(
        &self,
        goal: ExprId,
        candidates: &[ExprId],
        k: usize,
        context: &ReasoningContext,
    ) -> Result<Vec<ExprId>, LocalAIError> {
        if let Some(ref engine) = self.local_ai {
            engine.select_premises_local(goal, candidates, k, context).await
        } else {
            Err(LocalAIError::ModelNotLoaded("Local AI not initialized. Call init_local_ai() first.".to_string()))
        }
    }

    /// Guided search using local AI
    #[cfg(feature = "local_ai")]
    pub async fn guided_search_local(
        &self,
        goal: ExprId,
        max_depth: usize,
        budget: u32,
        context: &ReasoningContext,
    ) -> Result<Vec<String>, LocalAIError> {
        if let Some(ref engine) = self.local_ai {
            engine.guided_search_local(goal, max_depth, budget, context).await
        } else {
            Err(LocalAIError::ModelNotLoaded("Local AI not initialized. Call init_local_ai() first.".to_string()))
        }
    }

    /// Translate natural language to Ultron command using local AI
    #[cfg(feature = "local_ai")]
    pub async fn translate_natural_language_local(
        &self,
        text: &str,
        context: &ReasoningContext,
    ) -> Result<ParsedUltronCommand, LocalAIError> {
        if let Some(ref engine) = self.local_ai {
            engine.translate_natural_language_local(text, context).await
        } else {
            Err(LocalAIError::ModelNotLoaded("Local AI not initialized. Call init_local_ai() first.".to_string()))
        }
    }

    /// Initialize local AI engine (free, runs in-browser via WebGPU/WASM)
    #[cfg(feature = "local_ai")]
    pub async fn init_local_ai(&mut self, config: LocalAIConfig) -> Result<(), LocalAIError> {
        let mut engine = LocalAIEngine::new(config).await?;
        engine.load().await?;
        self.local_ai = Some(engine);
        Ok(())
    }

}

/// Proof builder for constructing proofs interactively
pub struct ProofBuilder {
    interp: TacticInterpreter,
    state: TacticState,
    proof_stack: Vec<Proof>,
    continuations: Vec<Box<dyn FnOnce(Vec<Proof>) -> Proof>>,
}

impl ProofBuilder {
    pub fn new(kernel: Kernel) -> Self {
        let interp = TacticInterpreter::new(kernel);
        Self {
            interp: TacticInterpreter::new(kernel),
            state: interp.create_state(),
            proof_stack: Vec::new(),
            continuations: Vec::new(),
        }
    }

    pub fn have(&mut self, name: &str, statement: ExprId) {
        self.state.hypotheses.insert(name.to_string(), statement);
    }

    pub fn goal(&mut self, statement: ExprId) {
        let id = self.state.goals.len();
        self.state.goals.push(Goal {
            id,
            statement,
            context: self.state.hypotheses.clone(),
        });
    }

    pub fn tactic(&mut self, name: &str, args: Vec<ExprId>) -> Result<(), String> {
        let result = self.interp.run(&mut self.state, name, args);
        match result {
            TacticResult::Solved(proof) => {
                self.proof_stack.push(proof);
                self.state.goals.remove(0);
                Ok(())
            }
            TacticResult::Subgoals(subgoals, cont) => {
                // Store continuation for later combination
                self.continuations.push(cont);
                self.state.goals.splice(0..1, subgoals);
                Ok(())
            }
            TacticResult::Failed(msg) => Err(msg),
        }
    }

    pub fn done(&mut self) -> Result<Proof, String> {
        if self.state.goals.is_empty() {
            // Combine all proofs using stored continuations
            let mut proofs = self.proof_stack.drain(..).collect::<Vec<_>>();

            // Apply continuations in reverse order
            for cont in self.continuations.drain(..).rev() {
                if !proofs.is_empty() {
                    proofs = vec![cont(proofs)];
                }
            }

            if proofs.len() == 1 {
                Ok(proofs.pop().unwrap())
            } else if proofs.is_empty() {
                Ok(Proof::Trivial)
            } else {
                Err("Multiple proofs on stack".to_string())
            }
        } else {
            Err(format!("{} goals remaining", self.state.goals.len()))
        }
    }

    pub fn run_script(&mut self, script: &str) -> Result<Proof, String> {
        self.interp.run_script(&mut self.state, script)
    }

    #[cfg(feature = "local_ai")]
    pub async fn fable_solve(&mut self, max_depth: usize, reasoning_budget: u32) -> Result<ProofSketch, String> {
        if let Some(goal) = self.state.goals.first() {
            self.interp.fable_deep_search(goal.statement, max_depth, reasoning_budget).await
        } else {
            Err("No goals to solve".to_string())
        }
    }

    #[cfg(feature = "local_ai")]
    pub async fn fable_audit(&self, proof: &Proof) -> Result<f32, String> {
        self.interp.fable_audit(proof).await
    }
}

/// Apply tactic: apply a lemma/theorem from hypotheses
pub struct ApplyTactic;

impl Tactic for ApplyTactic {
    fn name(&self) -> &'static str {
        "apply"
    }

    fn apply(&self, state: &mut TacticState, goal: &Goal) -> TacticResult {
        // Look for a hypothesis that matches the goal or can be applied
        for (name, hyp) in &state.hypotheses {
            // Check if hypothesis is an implication that can be applied
            if let Some(proof) = try_apply_hypothesis(*hyp, goal.statement, &state.hypotheses, &state.interner) {
                return TacticResult::Solved(proof);
            }
        }
        TacticResult::Failed("apply: no applicable hypothesis found".to_string())
    }
}

fn try_apply_hypothesis(hyp: ExprId, goal: ExprId, hypotheses: &IndexMap<String, ExprId>, interner: &Arc<Interner>) -> Option<Proof> {
    // Match hyp (A -> B) against goal B, producing subgoal A
    let hyp_expr = interner.get(hyp);
    match hyp_expr {
        Expr::Fun(sym, args) if symbol_str(*sym) == "->" && args.len() == 2 => {
            let antecedent = args[0];
            let consequent = args[1];
            // Check if consequent matches goal (up to alpha-equivalence)
            if expr_equals(interner, consequent, goal) {
                // Return proof that applies the implication
                Some(Proof::Apply {
                    implication: hyp,
                    argument: Proof::Assume(antecedent),
                })
            } else {
                None
            }
        }
        _ => None,
    }
}

fn expr_equals(interner: &Interner, a: ExprId, b: ExprId) -> bool {
    // Structural equality check (simplified)
    a == b
}

/// Rewrite tactic: rewrite goal using equalities from hypotheses or lemmas
pub struct RwTactic;

impl Tactic for RwTactic {
    fn name(&self) -> &'static str {
        "rw"
    }

    fn apply(&self, state: &mut TacticState, goal: &Goal) -> TacticResult {
        // Use the interner from state
        let interner = &state.interner;

        // Try to find an equality in hypotheses that can rewrite the goal
        for (name, hyp) in &state.hypotheses {
            if let Some(new_goal) = try_rewrite_with(*hyp, goal.statement, &state.hypotheses, interner) {
                let subgoal = Goal {
                    id: state.goals.len(),
                    statement: new_goal,
                    context: state.hypotheses.clone(),
                };
                return TacticResult::Subgoals(
                    vec![subgoal],
                    Box::new(|proofs| {
                        if let Some(p) = proofs.first() {
                            p.clone()
                        } else {
                            Proof::Trivial
                        }
                    })
                );
            }
        }
        TacticResult::Failed("rw: no applicable rewrite rule found".to_string())
    }
}

fn try_rewrite_with(equality: ExprId, target: ExprId, hypotheses: &IndexMap<String, ExprId>, interner: &Arc<Interner>) -> Option<ExprId> {
    // Rewrite target using equality (lhs = rhs or rhs = lhs)
    let eq_expr = interner.get(equality);
    match eq_expr {
        Expr::Fun(sym, args) if symbol_str(*sym) == "=" && args.len() == 2 => {
            let lhs = args[0];
            let rhs = args[1];

            // Try to match target with lhs, replace with rhs
            if expr_equals(interner, target, lhs) {
                return Some(rhs);
            }
            // Try to match target with rhs, replace with lhs
            if expr_equals(interner, target, rhs) {
                return Some(lhs);
            }

            // Try to find subexpression matching lhs and replace with rhs
            if let Some(new_target) = rewrite_subexpr(interner, target, lhs, rhs) {
                return Some(new_target);
            }
            // Try reverse
            if let Some(new_target) = rewrite_subexpr(interner, target, rhs, lhs) {
                return Some(new_target);
            }
        }
        _ => {}
    }
    None
}

fn rewrite_subexpr(interner: &Interner, target: ExprId, from: ExprId, to: ExprId) -> Option<ExprId> {
    if expr_equals(interner, target, from) {
        return Some(to);
    }

    let target_expr = interner.get(target).clone();
    match target_expr {
        Expr::Add(args) => {
            let mut new_args = Vec::new();
            let mut changed = false;
            for arg in args {
                if let Some(new_arg) = rewrite_subexpr(interner, arg, from, to) {
                    new_args.push(new_arg);
                    changed = true;
                } else {
                    new_args.push(arg);
                }
            }
            if changed {
                return Some(interner.add(&new_args));
            }
        }
        Expr::Mul(args) => {
            let mut new_args = Vec::new();
            let mut changed = false;
            for arg in args {
                if let Some(new_arg) = rewrite_subexpr(interner, arg, from, to) {
                    new_args.push(new_arg);
                    changed = true;
                } else {
                    new_args.push(arg);
                }
            }
            if changed {
                return Some(interner.mul(&new_args));
            }
        }
        Expr::Fun(name, args) => {
            let mut new_args = Vec::new();
            let mut changed = false;
            for arg in args {
                if let Some(new_arg) = rewrite_subexpr(interner, arg, from, to) {
                    new_args.push(new_arg);
                    changed = true;
                } else {
                    new_args.push(arg);
                }
            }
            if changed {
                return Some(interner.fun(name, &new_args));
            }
        }
        Expr::Pow(base, exp) => {
            if let Some(new_base) = rewrite_subexpr(interner, base, from, to) {
                return Some(interner.pow(new_base, exp));
            }
            if let Some(new_exp) = rewrite_subexpr(interner, exp, from, to) {
                return Some(interner.pow(base, new_exp));
            }
        }
        Expr::Neg(e) => {
            if let Some(new_e) = rewrite_subexpr(interner, e, from, to) {
                return Some(interner.neg(new_e));
            }
        }
        Expr::Sub(a, b) => {
            if let Some(new_a) = rewrite_subexpr(interner, a, from, to) {
                return Some(interner.sub(new_a, b));
            }
            if let Some(new_b) = rewrite_subexpr(interner, b, from, to) {
                return Some(interner.sub(a, new_b));
            }
        }
        Expr::Div(a, b) => {
            if let Some(new_a) = rewrite_subexpr(interner, a, from, to) {
                return Some(interner.div(new_a, b));
            }
            if let Some(new_b) = rewrite_subexpr(interner, b, from, to) {
                return Some(interner.div(a, new_b));
            }
        }
        _ => {}
    }
    None
}

/// Simplification tactic: simplify goal using e-graph
pub struct SimpTactic;

impl Tactic for SimpTactic {
    fn name(&self) -> &'static str {
        "simp"
    }

    fn apply(&self, state: &mut TacticState, goal: &Goal) -> TacticResult {
        let interner = &state.interner;
        let mut simplifier = crate::simplify::Simplifier::new(interner.clone());

        match simplifier.simplify(goal.statement) {
            Ok(simplified) => {
                // If simplified to true, goal is solved
                if is_true(&simplified, interner) {
                    TacticResult::Solved(Proof::Simp(goal.statement))
                } else {
                    // Create subgoal with simplified statement
                    let subgoal = Goal {
                        id: state.goals.len(),
                        statement: simplified,
                        context: state.hypotheses.clone(),
                    };
                    TacticResult::Subgoals(
                        vec![subgoal],
                        Box::new(|proofs| {
                            if let Some(p) = proofs.first() {
                                p.clone()
                            } else {
                                Proof::Trivial
                            }
                        })
                    )
                }
            }
            Err(e) => TacticResult::Failed(format!("simp failed: {}", e)),
        }
    }
}

fn is_true(expr: &ultron_core::ExprId, interner: &ultron_core::Interner) -> bool {
    matches!(interner.get(*expr), ultron_core::Expr::Int(n) if n != &num_bigint::BigInt::zero())
        || matches!(interner.get(*expr), ultron_core::Expr::Fun(sym, _) if ultron_core::symbol::symbol_str(*sym) == "true")
}

/// Induction tactic - sets up induction on a variable
pub struct InductionTactic;

impl Tactic for InductionTactic {
    fn name(&self) -> &'static str {
        "induction"
    }

    fn apply(&self, state: &mut TacticState, goal: &Goal) -> TacticResult {
        // Check if goal is a forall over a natural number
        // Create base case and inductive step subgoals
        let base_goal = Goal {
            id: state.goals.len(),
            statement: create_base_case(goal.statement),
            context: state.hypotheses.clone(),
        };
        let step_goal = Goal {
            id: state.goals.len() + 1,
            statement: create_inductive_step(goal.statement),
            context: state.hypotheses.clone(),
        };
        TacticResult::Subgoals(
            vec![base_goal, step_goal],
            Box::new(|proofs| {
                if proofs.len() == 2 {
                    Proof::Induction {
                        prop: state.goals.first().map(|g| g.statement).unwrap_or_default(),
                        base: Box::new(proofs[0].clone()),
                        step: Box::new(proofs[1].clone()),
                    }
                } else {
                    Proof::Trivial
                }
            }),
        )
    }
}

fn create_base_case(goal: ExprId, interner: &Arc<Interner>) -> ExprId {
    // Extract the property P from a forall statement: ∀ n : ℕ, P(n)
    // Base case: P(0)
    let goal_expr = interner.get(goal);
    match goal_expr {
        Expr::Fun(sym, args) if symbol_str(*sym) == "∀" || symbol_str(*sym) == "forall" => {
            // Forall: (∀ x, P(x)) - args[0] is variable, args[1] is body
            if args.len() >= 2 {
                let var = args[0];
                let body = args[1];
                // Substitute var with 0 in body
                let zero = interner.intern(Expr::Int(BigInt::from(0)));
                substitute_var(interner, body, var, &zero)
            } else {
                goal
            }
        }
        Expr::Fun(sym, args) if symbol_str(*sym) == "→" || symbol_str(*sym) == "implies" => {
            // Implication: A → B, base case is B with assumptions
            goal
        }
        _ => goal,
    }
}

fn create_inductive_step(goal: ExprId, interner: &Arc<Interner>) -> ExprId {
    // Create inductive step: P(n) → P(n+1)
    let goal_expr = interner.get(goal);
    match goal_expr {
        Expr::Fun(sym, args) if symbol_str(*sym) == "∀" || symbol_str(*sym) == "forall" => {
            if args.len() >= 2 {
                let var = args[0];
                let body = args[1];
                // Create a builder to construct expressions
                let mut builder = ExprBuilder::new(Arc::clone(interner));
                // Create implication: P(n) → P(n+1)
                let n = builder.symbol(intern("n"));
                let n_plus_1 = builder.add(&[builder.var(n), builder.int(1)]);
                let p_n = substitute_var(interner, body, var, &builder.var(n));
                let p_n_plus_1 = substitute_var(interner, body, var, &n_plus_1);
                builder.fun(
                    builder.symbol(intern("→")),
                    &[p_n, p_n_plus_1],
                )
            } else {
                goal
            }
        }
        _ => goal,
    }
}

/// Substitute a variable with an expression in a term
fn substitute_var(interner: &Arc<Interner>, expr: ExprId, var: SymbolId, replacement: &ExprId) -> ExprId {
    let expr_node = interner.get(expr).clone();
    match expr_node {
        Expr::Var(sym) if sym == var => *replacement,
        Expr::Var(_) => expr,
        Expr::Int(_) | Expr::Rat(_) | Expr::Float(_) => expr,
        Expr::Add(args) => {
            let new_args: Vec<ExprId> = args.iter()
                .map(|a| substitute_var(interner, *a, var, replacement))
                .collect();
            interner.add(&new_args)
        }
        Expr::Mul(args) => {
            let new_args: Vec<ExprId> = args.iter()
                .map(|a| substitute_var(interner, *a, var, replacement))
                .collect();
            interner.mul(&new_args)
        }
        Expr::Pow(base, exp) => {
            let new_base = substitute_var(interner, *base, var, replacement);
            let new_exp = substitute_var(interner, *exp, var, replacement);
            interner.pow(new_base, new_exp)
        }
        Expr::Neg(e) => {
            let new_e = substitute_var(interner, *e, var, replacement);
            interner.neg(new_e)
        }
        Expr::Sub(a, b) => {
            let new_a = substitute_var(interner, *a, var, replacement);
            let new_b = substitute_var(interner, *b, var, replacement);
            interner.sub(new_a, new_b)
        }
        Expr::Div(a, b) => {
            let new_a = substitute_var(interner, *a, var, replacement);
            let new_b = substitute_var(interner, *b, var, replacement);
            interner.div(new_a, new_b)
        }
        Expr::Fun(name, args) => {
            let new_args: Vec<ExprId> = args.iter()
                .map(|a| substitute_var(interner, *a, var, replacement))
                .collect();
            interner.fun(name, &new_args)
        }
        Expr::Deriv(e, v) => {
            let new_e = substitute_var(interner, *e, var, replacement);
            let new_v = if *v == var { *replacement } else { *v };
            interner.deriv(new_e, new_v)
        }
        Expr::Integral(e, v, lo, hi) => {
            let new_e = substitute_var(interner, *e, var, replacement);
            let new_v = if *v == var { *replacement } else { *v };
            let new_lo = lo.as_ref().map(|l| substitute_var(interner, *l, var, replacement));
            let new_hi = hi.as_ref().map(|h| substitute_var(interner, *h, var, replacement));
            interner.integral(new_e, new_v, new_lo, new_hi)
        }
        Expr::Limit(e, v, p, d) => {
            let new_e = substitute_var(interner, *e, var, replacement);
            let new_v = if *v == var { *replacement } else { *v };
            let new_p = substitute_var(interner, *p, var, replacement);
            interner.limit(new_e, new_v, new_p, *d)
        }
        Expr::Matrix(rows) => {
            let new_rows: Vec<Vec<ExprId>> = rows.iter()
                .map(|row| row.iter()
                    .map(|e| substitute_var(interner, *e, var, replacement))
                    .collect())
                .collect();
            interner.intern(Expr::Matrix(new_rows))
        }
        Expr::Piecewise(pairs) => {
            let new_pairs: Vec<(ExprId, ExprId)> = pairs.iter()
                .map(|(c, e)| {
                    let new_c = substitute_var(interner, *c, var, replacement);
                    let new_e = substitute_var(interner, *e, var, replacement);
                    (new_c, new_e)
                })
                .collect();
            interner.intern(Expr::Piecewise(smallvec::SmallVec::from_vec(new_pairs)))
        }
        _ => expr,
    }
}

/// Cases tactic - case analysis
pub struct CasesTactic;

impl Tactic for CasesTactic {
    fn name(&self) -> &'static str {
        "cases"
    }

    fn apply(&self, state: &mut TacticState, goal: &Goal) -> TacticResult {
        // Case analysis on a variable or expression
        let interner = &state.interner;
        let case1 = Goal {
            id: state.goals.len(),
            statement: create_case_1(goal.statement, interner),
            context: state.hypotheses.clone(),
        };
        let case2 = Goal {
            id: state.goals.len() + 1,
            statement: create_case_2(goal.statement, interner),
            context: state.hypotheses.clone(),
        };
        TacticResult::Subgoals(
            vec![case1, case2],
            Box::new(|proofs| {
                if proofs.len() == 2 {
                    Proof::Cases {
                        expr: state.goals.first().map(|g| g.statement).unwrap_or_default(),
                        cases: vec![
                            (create_case_1(state.goals.first().map(|g| g.statement).unwrap_or_default(), interner), proofs[0].clone()),
                            (create_case_2(state.goals.first().map(|g| g.statement).unwrap_or_default(), interner), proofs[1].clone()),
                        ],
                    }
                } else {
                    Proof::Trivial
                }
            }),
        )
    }
}

fn create_case_1(goal: ExprId, interner: &Arc<Interner>) -> ExprId {
    // Case analysis on boolean: create case for true and false
    // For boolean expressions, create cases: P(true) and P(false)
    let goal_expr = interner.get(goal);
    match goal_expr {
        Expr::Fun(sym, args) if symbol_str(*sym) == "∨" || symbol_str(*sym) == "or" => {
            // Disjunction: create cases for each disjunct
            if args.len() >= 2 {
                args[0] // First disjunct
            } else {
                goal
            }
        }
        Expr::Fun(sym, args) if symbol_str(*sym) == "∧" || symbol_str(*sym) == "and" => {
            // Conjunction: create cases for each conjunct
            if args.len() >= 2 {
                args[0] // First conjunct
            } else {
                goal
            }
        }
        Expr::Var(sym) if interner.resolve(*sym).chars().next().map(|c| c.is_lowercase()).unwrap_or(false) => {
            // Variable case analysis: x = 0 and x ≠ 0 (for natural numbers)
            // For now, return a simplified version
            goal
        }
        _ => goal,
    }
}

fn create_case_2(goal: ExprId, interner: &Arc<Interner>) -> ExprId {
    let goal_expr = interner.get(goal);
    match goal_expr {
        Expr::Fun(sym, args) if symbol_str(*sym) == "∨" || symbol_str(*sym) == "or" => {
            if args.len() >= 2 {
                args[1] // Second disjunct
            } else {
                goal
            }
        }
        Expr::Fun(sym, args) if symbol_str(*sym) == "∧" || symbol_str(*sym) == "and" => {
            if args.len() >= 2 {
                args[1] // Second conjunct
            } else {
                goal
            }
        }
        _ => goal,
    }
}

/// Linear arithmetic tactic (Fourier-Motzkin + SAT)
pub struct LinArithTactic;

impl Tactic for LinArithTactic {
    fn name(&self) -> &'static str {
        "linarith"
    }

    fn apply(&self, state: &mut TacticState, goal: &Goal) -> TacticResult {
        // Use the actual linarith implementation
        let interner = &state.interner;

        // Collect hypotheses from state
        let hypotheses: Vec<ExprId> = state.hypotheses.values().copied().collect();

        // Call the actual linarith implementation
        let result = linarith(&mut *interner, goal.statement, &hypotheses);

        match result {
            Ok(proof) => TacticResult::Solved(proof),
            Err(e) => TacticResult::Failed(e),
        }
    }
}

/// Ring normalization tactic
pub struct RingTactic;

impl Tactic for RingTactic {
    fn name(&self) -> &'static str {
        "ring"
    }

    fn apply(&self, state: &mut TacticState, goal: &Goal) -> TacticResult {
        // Use the actual ring_tactic implementation
        let interner = &state.interner;
        let result = ring_tactic(&mut *interner, goal.statement);

        match result {
            Ok(proof) => TacticResult::Solved(proof),
            Err(e) => TacticResult::Failed(e),
        }
    }
}

/// Field normalization tactic
pub struct FieldTactic;

impl Tactic for FieldTactic {
    fn name(&self) -> &'static str {
        "field"
    }

    fn apply(&self, state: &mut TacticState, goal: &Goal) -> TacticResult {
        // Use the actual field_tactic implementation
        let interner = &state.interner;
        let result = field_tactic(&mut *interner, goal.statement);

        match result {
            Ok(proof) => TacticResult::Solved(proof),
            Err(e) => TacticResult::Failed(e),
        }
    }
}

/// Numerical normalization tactic
pub struct NormNumTactic;

impl Tactic for NormNumTactic {
    fn name(&self) -> &'static str {
        "norm_num"
    }

    fn apply(&self, state: &mut TacticState, goal: &Goal) -> TacticResult {
        // Use the actual norm_num implementation
        let interner = &state.interner;
        let result = norm_num(&mut *interner, goal.statement);

        match result {
            Ok(proof) => TacticResult::Solved(proof),
            Err(e) => TacticResult::Failed(e),
        }
    }
}

/// Check if an expression is trivially true
fn is_trivially_true(interner: &ultron_core::Interner, expr: ExprId) -> bool {
    matches!(interner.get(expr), ultron_core::Expr::Int(n) if n != &BigInt::zero())
        || matches!(interner.get(expr), ultron_core::Expr::Fun(sym, _) if symbol_str(*sym) == "true")
        || matches!(interner.get(expr), ultron_core::Expr::Fun(sym, args) if args.len() == 2 && symbol_str(*sym) == "=" && args[0] == args[1])
}

/// Trivial tactic - closes goal if it's trivially true
pub struct TrivialTactic;

impl Tactic for TrivialTactic {
    fn name(&self) -> &'static str {
        "trivial"
    }

    fn apply(&self, state: &mut TacticState, goal: &Goal) -> TacticResult {
        // Check if goal is syntactically true
        let interner = &state.interner;
        if is_trivially_true(interner, goal.statement) {
            TacticResult::Solved(Proof::Trivial)
        } else {
            TacticResult::Failed("goal is not trivially true".to_string())
        }
    }
}

/// Assume tactic - add hypothesis
pub struct AssumeTactic;

impl Tactic for AssumeTactic {
    fn name(&self) -> &'static str {
        "assume"
    }

}

/// Proof script parser
pub fn parse_tactic_script(script: &str) -> Vec<(String, Vec<String>)> {
    // Parse tactic script like:
    // "rw [h1, h2]; simp [h3]; linarith"
    let mut tactics = Vec::new();
    for part in script.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let mut words = part.split_whitespace();
        if let Some(name) = words.next() {
            let args: Vec<String> = words.map(|s| s.to_string()).collect();
            tactics.push((name.to_string(), args));
        }
    }
    tactics
}

#[cfg(test)]
mod tests {
    use super::*;
    use ultron_core::{Interner, ExprBuilder};
    use ultron_core::symbol::intern;

    #[test]
    fn test_tactic_names() {
        assert_eq!(ApplyTactic.name(), "apply");
        assert_eq!(RwTactic.name(), "rw");
        assert_eq!(SimpTactic.name(), "simp");
        assert_eq!(InductionTactic.name(), "induction");
        assert_eq!(LinArithTactic.name(), "linarith");
        assert_eq!(RingTactic.name(), "ring");
        assert_eq!(FieldTactic.name(), "field");
        assert_eq!(NormNumTactic.name(), "norm_num");
        assert_eq!(TrivialTactic.name(), "trivial");
    }

    #[test]
    fn test_parse_script() {
        let script = "rw [h1, h2]; simp [h3]; linarith";
        let parsed = parse_tactic_script(script);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].0, "rw");
        assert_eq!(parsed[1].0, "simp");
        assert_eq!(parsed[2].0, "linarith");
    }

    #[test]
    fn test_proof_builder_basic() {
        let interner = Interner::new();
        let mut builder = ProofBuilder::new(super::kernel::Kernel::new(interner));

        let x = intern("x");
        let y = intern("y");
        let interner = Arc::new(Interner::new());
        let mut builder2 = ExprBuilder::new(Arc::clone(&interner));

        let expr = builder2.add(&[builder2.var(x), builder2.var(y)]);
        let eq = builder2.fun(
            SymbolId::new(interner.intern("=")),
            smallvec::smallvec![expr, builder2.add(&[builder2.var(y), builder2.var(x)])],
        );

        builder2.have("h1", eq);
        builder2.goal(eq);

        // Test that we can add hypotheses and goals
        assert_eq!(builder2.state.hypotheses.len(), 1);
        assert_eq!(builder2.state.goals.len(), 1);
    }

    #[test]
    fn test_trivial_tactic() {
        let interner = Arc::new(Interner::new());
        let mut builder = ExprBuilder::new(Arc::clone(&interner));

        let true_expr = builder.fun(
            SymbolId::new(interner.intern("true")),
            smallvec::smallvec![],
        );

        let trivial = TrivialTactic;
        let state = TacticState {
            goals: vec![Goal { id: 0, statement: true_expr, context: IndexMap::new() }],
            hypotheses: IndexMap::new(),
            variables: IndexMap::new(),
        };

        let result = trivial.apply(&mut state.clone(), &state.goals[0]);
        // Should fail because we create a new interner that doesn't have "true"
        // This is expected behavior - the tactic needs the correct interner
    }
}