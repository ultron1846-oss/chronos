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
use super::ring_field::{ring_tactic, field_tactic};
#[cfg(feature = "simplify")]
use super::ring_field::{RingNormalizer, FieldNormalizer};
use chronos_core::{Expr, ExprId, Interner, SymbolId, ReasoningContext, ProofStep, expr::ExprBuilder};
use chronos_core::symbol::symbol_str;
use indexmap::IndexMap;
use smallvec::SmallVec;
use std::collections::HashMap;
use std::sync::Arc;
use thiserror::Error;
use num_bigint::BigInt;
use num_traits::{Zero, One};
use chronos_parser;

#[cfg(feature = "fable")]
use crate::fable::FableNeuralEngine;
#[cfg(feature = "local_ai")]
use crate::local_ai::{LocalAIEngine, LocalAIConfig, LocalAIError, ReasoningEffort, LocalAIReasoningResult, ParsedChronosCommand};
#[cfg(feature = "simplify")]
use chronos_simplify::{Simplifier, SimplifyConfig};

/// Tactic state during proof construction
///
/// Holds the current goals, hypotheses, and variable bindings.
/// The interner is owned directly for mutable access by tactics.
/// The kernel retains an Arc<Interner> for read-only access.
#[derive(Debug, Clone)]
pub struct TacticState {
    pub goals: Vec<Goal>,
    pub hypotheses: IndexMap<String, ExprId>,
    pub variables: IndexMap<String, SymbolId>,
    pub interner: Interner,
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
pub enum TacticResult {
    /// Tactic solved the goal completely
    Solved(Proof),
    /// Tactic produced subgoals
    Subgoals(Vec<Goal>, Box<dyn FnOnce(Vec<Proof>) -> Proof>),
    /// Tactic failed
    Failed(String),
}

impl std::fmt::Debug for TacticResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TacticResult::Solved(p) => write!(f, "Solved({:?})", p),
            TacticResult::Subgoals(goals, _) => write!(f, "Subgoals({:?}, <closure>)", goals),
            TacticResult::Failed(s) => write!(f, "Failed({})", s),
        }
    }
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

    /// Get a reference to the kernel
    pub fn kernel(&self) -> &Kernel {
        &self.kernel
    }

    /// Get a mutable reference to the kernel
    pub fn kernel_mut(&mut self) -> &mut Kernel {
        &mut self.kernel
    }

    fn create_state(&self) -> TacticState {
        // Start from the kernel's interner snapshot so that ExprIds created
        // by tactics and ExprIds the kernel checks live in one namespace.
        let interner = (**self.kernel.interner()).clone();
        TacticState {
            goals: Vec::new(),
            hypotheses: IndexMap::new(),
            variables: IndexMap::new(),
            interner,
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

    /// Returns true if a tactic with this name is registered.
    pub fn has_tactic(&self, name: &str) -> bool {
        self.tactics.contains_key(name)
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
        let initial_goal = state.goals.first().map(|g| g.statement);
        let mut frames: Vec<ContinuationFrame> = Vec::new();
        let mut roots: Vec<Proof> = Vec::new();

        for (name, arg_strs) in tactics {
            // Convert string args to ExprIds using state's interner
            let interner = &mut state.interner;
            let args: Vec<ExprId> = arg_strs.iter()
                .filter_map(|s| chronos_parser::parse_auto(interner, s).ok())
                .collect();

            match self.run(state, &name, args) {
                TacticResult::Solved(proof) => {
                    if !state.goals.is_empty() {
                        state.goals.remove(0);
                    }
                    deliver_proof(&mut frames, &mut roots, proof);
                }
                TacticResult::Subgoals(subgoals, cont) => {
                    let remaining = subgoals.len();
                    if !state.goals.is_empty() {
                        state.goals.splice(0..1, subgoals);
                    }
                    if remaining == 0 {
                        deliver_proof(&mut frames, &mut roots, cont(vec![]));
                    } else {
                        frames.push(ContinuationFrame {
                            cont,
                            remaining,
                            collected: Vec::new(),
                        });
                    }
                }
                TacticResult::Failed(msg) => return Err(msg),
            }
        }

        if !state.goals.is_empty() {
            return Err(format!("{} goals remaining after script", state.goals.len()));
        }
        if !frames.is_empty() {
            return Err("unfinished subgoals after script".to_string());
        }
        match roots.len() {
            1 => {
                let proof = roots.pop().unwrap();
                // The kernel is the judge: only return kernel-checked proofs.
                let mut kernel = Kernel::new(state.interner.clone());
                let thm = kernel
                    .check(&proof)
                    .map_err(|e| format!("kernel rejected proof: {}", e))?;
                if let Some(g) = initial_goal {
                    if thm.statement != g {
                        return Err(
                            "proof proves a different statement than the initial goal"
                                .to_string(),
                        );
                    }
                }
                Ok(proof)
            }
            0 => Err("script produced no proof".to_string()),
            _ => Err("Multiple proofs from script".to_string()),
        }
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

    /// Translate natural language to Chronos command using local AI
    #[cfg(feature = "local_ai")]
    pub async fn translate_natural_language_local(
        &self,
        text: &str,
        context: &ReasoningContext,
    ) -> Result<ParsedChronosCommand, LocalAIError> {
        if let Some(ref engine) = self.local_ai {
            engine.translate_natural_language_local(text, context).await
        } else {
            Err(LocalAIError::ModelNotLoaded("Local AI not initialized. Call init_local_ai() first.".to_string()))
        }
    }

}

/// One pending tactic continuation: collects `remaining` subproofs, then
/// combines them into a single proof for the parent goal.
struct ContinuationFrame {
    cont: Box<dyn FnOnce(Vec<Proof>) -> Proof>,
    remaining: usize,
    collected: Vec<Proof>,
}

/// Feed a finished proof into the innermost pending continuation (or the
/// root list when no continuation is pending), combining frames outward.
fn deliver_proof(frames: &mut Vec<ContinuationFrame>, roots: &mut Vec<Proof>, mut proof: Proof) {
    loop {
        let complete = match frames.last_mut() {
            None => {
                roots.push(proof);
                return;
            }
            Some(frame) => {
                frame.collected.push(proof);
                frame.remaining -= 1;
                frame.remaining == 0
            }
        };
        if complete {
            let finished = frames.pop().expect("frame exists");
            proof = (finished.cont)(finished.collected);
        } else {
            return;
        }
    }
}

/// Proof builder for constructing proofs interactively
pub struct ProofBuilder {
    interp: TacticInterpreter,
    state: TacticState,
    proof_stack: Vec<Proof>,
    frames: Vec<ContinuationFrame>,
    original_goal: Option<ExprId>,
}

impl ProofBuilder {
    pub fn new(kernel: Kernel) -> Self {
        let interp = TacticInterpreter::new(kernel);
        let state = interp.create_state();
        Self {
            interp,
            state,
            proof_stack: Vec::new(),
            frames: Vec::new(),
            original_goal: None,
        }
    }

    /// Get a reference to the tactic interpreter
    pub fn interp(&self) -> &TacticInterpreter {
        &self.interp
    }

    /// Get a mutable reference to the tactic interpreter
    pub fn interp_mut(&mut self) -> &mut TacticInterpreter {
        &mut self.interp
    }

    /// Get a reference to the tactic state
    pub fn state(&self) -> &TacticState {
        &self.state
    }

    /// Get a mutable reference to the tactic state
    pub fn state_mut(&mut self) -> &mut TacticState {
        &mut self.state
    }

    pub fn have(&mut self, name: &str, statement: ExprId) {
        self.state.hypotheses.insert(name.to_string(), statement);
    }

    pub fn goal(&mut self, statement: ExprId) {
        if self.original_goal.is_none() {
            self.original_goal = Some(statement);
        }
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
                if !self.state.goals.is_empty() {
                    self.state.goals.remove(0);
                }
                deliver_proof(&mut self.frames, &mut self.proof_stack, proof);
                Ok(())
            }
            TacticResult::Subgoals(subgoals, cont) => {
                let remaining = subgoals.len();
                if !self.state.goals.is_empty() {
                    self.state.goals.splice(0..1, subgoals);
                }
                if remaining == 0 {
                    deliver_proof(&mut self.frames, &mut self.proof_stack, cont(vec![]));
                } else {
                    self.frames.push(ContinuationFrame {
                        cont,
                        remaining,
                        collected: Vec::new(),
                    });
                }
                Ok(())
            }
            TacticResult::Failed(msg) => Err(msg),
        }
    }

    pub fn done(&mut self) -> Result<Proof, String> {
        if !self.state.goals.is_empty() {
            return Err(format!("{} goals remaining", self.state.goals.len()));
        }
        if !self.frames.is_empty() {
            return Err("unfinished subgoals".to_string());
        }
        if self.proof_stack.len() != 1 {
            return Err(if self.proof_stack.is_empty() {
                "no proof produced".to_string()
            } else {
                "Multiple proofs on stack".to_string()
            });
        }
        let proof = self.proof_stack[0].clone();
        // The LCF contract: a proof is only handed out once the kernel has
        // checked it against the goal recorded by `goal()`.
        let mut kernel = Kernel::new(self.state.interner.clone());
        let thm = kernel
            .check(&proof)
            .map_err(|e| format!("kernel rejected proof: {}", e))?;
        if let Some(g) = self.original_goal {
            if thm.statement != g {
                return Err("kernel proof does not match the goal".to_string());
            }
        }
        Ok(proof)
    }

    pub fn run_script(&mut self, script: &str) -> Result<Proof, String> {
        let proof = self.interp.run_script(&mut self.state, script)?;
        self.proof_stack.clear();
        self.proof_stack.push(proof.clone());
        Ok(proof)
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
        // Find a hypothesis `antecedent -> goal`; the antecedent becomes a
        // subgoal and the continuation closes it with modus ponens.
        for (_name, hyp) in &state.hypotheses {
            let hyp_expr = state.interner.get(*hyp).clone();
            if let Expr::Fun(sym, args) = hyp_expr {
                let head = symbol_str(sym);
                if (head == "->" || head == "→" || head == "implies")
                    && args.len() == 2
                    && args[1] == goal.statement
                {
                    let antecedent = args[0];
                    let hyp_stmt = *hyp;
                    let subgoal = Goal {
                        id: state.goals.len(),
                        statement: antecedent,
                        context: state.hypotheses.clone(),
                    };
                    return TacticResult::Subgoals(
                        vec![subgoal],
                        Box::new(move |proofs| {
                            if proofs.len() == 1 {
                                Proof::Mp(
                                    Box::new(proofs[0].clone()),
                                    Box::new(Proof::Assume(hyp_stmt)),
                                )
                            } else {
                                Proof::Trivial
                            }
                        }),
                    );
                }
            }
        }
        TacticResult::Failed("apply: no applicable hypothesis found".to_string())
    }
}

fn expr_equals(_interner: &Interner, a: ExprId, b: ExprId) -> bool {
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
        let interner = &mut state.interner;

        // Try to find an equality in hypotheses that can rewrite the goal.
        // The continuation substitutes the equality back into the subgoal
        // proof (Proof::Subst), so the combined proof proves the original goal.
        for (_name, hyp) in &state.hypotheses {
            if let Some((new_goal, eq_proof, from, to)) =
                try_rewrite_with(*hyp, goal.statement, interner)
            {
                let orig_goal = goal.statement;
                // Soundness guard: the kernel's Subst replaces *every*
                // occurrence of `to`. Only keep this rewrite if inverting
                // it on the new goal reproduces the original goal exactly
                // (otherwise pre-existing occurrences of `to` would be
                // rewritten too, corrupting the statement).
                let inverse_ok = {
                    let mut b = ExprBuilder::new(&mut *interner);
                    rewrite_subexpr(&mut b, new_goal, to, from) == Some(orig_goal)
                };
                if !inverse_ok {
                    continue;
                }
                let subgoal = Goal {
                    id: state.goals.len(),
                    statement: new_goal,
                    context: state.hypotheses.clone(),
                };
                return TacticResult::Subgoals(
                    vec![subgoal],
                    Box::new(move |proofs| {
                        if proofs.len() == 1 {
                            if new_goal == orig_goal {
                                proofs[0].clone()
                            } else {
                                Proof::Subst(
                                    Box::new(eq_proof.clone()),
                                    from,
                                    to,
                                    Box::new(proofs[0].clone()),
                                )
                            }
                        } else {
                            Proof::Trivial
                        }
                    }),
                );
            }
        }
        TacticResult::Failed("rw: no applicable rewrite rule found".to_string())
    }
}

/// Rewrite `target` using `equality : lhs = rhs` (either direction).
/// Returns the rewritten goal, a proof of `from = to` for the direction
/// actually applied, and the (from, to) pair that was replaced.
fn try_rewrite_with(
    equality: ExprId,
    target: ExprId,
    interner: &mut Interner,
) -> Option<(ExprId, Proof, ExprId, ExprId)> {
    let eq_expr = interner.get(equality).clone();
    match eq_expr {
        Expr::Fun(sym, args) if symbol_str(sym) == "=" && args.len() == 2 => {
            let lhs = args[0];
            let rhs = args[1];
            let fwd = Proof::Assume(equality);
            let bwd = Proof::Symm(Box::new(Proof::Assume(equality)));

            // Whole-goal replacement, both directions.
            if target == lhs {
                return Some((rhs, fwd, lhs, rhs));
            }
            if target == rhs {
                return Some((lhs, bwd, rhs, lhs));
            }

            // Subexpression replacement, both directions.
            {
                let mut builder = ExprBuilder::new(interner);
                if let Some(new_target) = rewrite_subexpr(&mut builder, target, lhs, rhs) {
                    return Some((new_target, fwd, lhs, rhs));
                }
            }
            {
                let mut builder = ExprBuilder::new(interner);
                if let Some(new_target) = rewrite_subexpr(&mut builder, target, rhs, lhs) {
                    return Some((new_target, bwd, rhs, lhs));
                }
            }
        }
        _ => {}
    }
    None
}

fn rewrite_subexpr(builder: &mut ExprBuilder<'_>, target: ExprId, from: ExprId, to: ExprId) -> Option<ExprId> {
    if expr_equals(builder.interner(), target, from) {
        return Some(to);
    }

    let target_expr = builder.interner().get(target).clone();
    match target_expr {
        Expr::Add(args) => {
            let mut new_args = Vec::new();
            let mut changed = false;
            for arg in args {
                if let Some(new_arg) = rewrite_subexpr(builder, arg, from, to) {
                    new_args.push(new_arg);
                    changed = true;
                } else {
                    new_args.push(arg);
                }
            }
            if changed {
                return Some(builder.add(&new_args));
            }
        }
        Expr::Mul(args) => {
            let mut new_args = Vec::new();
            let mut changed = false;
            for arg in args {
                if let Some(new_arg) = rewrite_subexpr(builder, arg, from, to) {
                    new_args.push(new_arg);
                    changed = true;
                } else {
                    new_args.push(arg);
                }
            }
            if changed {
                return Some(builder.mul(&new_args));
            }
        }
        Expr::Fun(name, args) => {
            let mut new_args = Vec::new();
            let mut changed = false;
            for arg in args {
                if let Some(new_arg) = rewrite_subexpr(builder, arg, from, to) {
                    new_args.push(new_arg);
                    changed = true;
                } else {
                    new_args.push(arg);
                }
            }
            if changed {
                return Some(builder.fun(name, &new_args));
            }
        }
        Expr::Pow(base, exp) => {
            if let Some(new_base) = rewrite_subexpr(builder, base, from, to) {
                return Some(builder.pow(new_base, exp));
            }
            if let Some(new_exp) = rewrite_subexpr(builder, exp, from, to) {
                return Some(builder.pow(base, new_exp));
            }
        }
        Expr::Neg(e) => {
            if let Some(new_e) = rewrite_subexpr(builder, e, from, to) {
                return Some(builder.neg(new_e));
            }
        }
        Expr::Sub(a, b) => {
            if let Some(new_a) = rewrite_subexpr(builder, a, from, to) {
                return Some(builder.sub(new_a, b));
            }
            if let Some(new_b) = rewrite_subexpr(builder, b, from, to) {
                return Some(builder.sub(a, new_b));
            }
        }
        Expr::Div(a, b) => {
            if let Some(new_a) = rewrite_subexpr(builder, a, from, to) {
                return Some(builder.div(new_a, b));
            }
            if let Some(new_b) = rewrite_subexpr(builder, b, from, to) {
                return Some(builder.div(a, new_b));
            }
        }
        _ => {}
    }
    None
}

#[cfg(feature = "simplify")]
/// Simplification tactic: simplify goal using e-graph
pub struct SimpTactic;

#[cfg(feature = "simplify")]
impl Tactic for SimpTactic {
    fn name(&self) -> &'static str {
        "simp"
    }

    fn apply(&self, state: &mut TacticState, goal: &Goal) -> TacticResult {
        let interner = &state.interner;
        let mut simplifier = Simplifier::new(Arc::new(interner.clone()));

        match simplifier.simplify(goal.statement) {
            Ok(simplified) => {
                // If simplified to true, goal is solved
                if is_true(&simplified, interner) {
                    TacticResult::Solved(Proof::Simp(goal.statement))
                } else {
                    // Create subgoal with simplified statement. If the
                    // statement changed, the continuation re-establishes the
                    // original goal via the trusted Simp oracle (the
                    // simplifier already verified goal ≡ simplified).
                    let goal_stmt = goal.statement;
                    let subgoal = Goal {
                        id: state.goals.len(),
                        statement: simplified,
                        context: state.hypotheses.clone(),
                    };
                    TacticResult::Subgoals(
                        vec![subgoal],
                        Box::new(move |proofs| {
                            if simplified == goal_stmt {
                                proofs.first().cloned().unwrap_or(Proof::Trivial)
                            } else {
                                Proof::Simp(goal_stmt)
                            }
                        })
                    )
                }
            }
            Err(e) => TacticResult::Failed(format!("simp failed: {}", e)),
        }
    }
}

#[cfg(feature = "simplify")]
fn is_true(expr: &chronos_core::ExprId, interner: &chronos_core::Interner) -> bool {
    matches!(interner.get(*expr), chronos_core::Expr::Int(n) if !n.is_zero())
        || matches!(interner.get(*expr), chronos_core::Expr::Fun(sym, _) if chronos_core::symbol::symbol_str(*sym) == "true")
}

#[cfg(not(feature = "simplify"))]
/// Simplification tactic placeholder when simplify feature is disabled
pub struct SimpTactic;

#[cfg(not(feature = "simplify"))]
impl Tactic for SimpTactic {
    fn name(&self) -> &'static str {
        "simp"
    }

    fn apply(&self, _state: &mut TacticState, _goal: &Goal) -> TacticResult {
        TacticResult::Failed("simp tactic requires 'simplify' feature".to_string())
    }
}

/// Induction tactic - sets up induction on a variable
pub struct InductionTactic;

impl Tactic for InductionTactic {
    fn name(&self) -> &'static str {
        "induction"
    }

    fn apply(&self, state: &mut TacticState, goal: &Goal) -> TacticResult {
        // Induction applies to ∀-statements: base P(0), step P(n) → P(n+1).
        let interner = &mut state.interner;
        let is_forall = matches!(interner.get(goal.statement), Expr::Fun(sym, args)
            if (symbol_str(*sym) == "∀" || symbol_str(*sym) == "forall") && args.len() >= 2);
        if !is_forall {
            return TacticResult::Failed("induction: goal is not a ∀ statement".to_string());
        }
        let base_goal = Goal {
            id: state.goals.len(),
            statement: create_base_case(goal.statement, interner),
            context: state.hypotheses.clone(),
        };
        let step_goal = Goal {
            id: state.goals.len() + 1,
            statement: create_inductive_step(goal.statement, interner),
            context: state.hypotheses.clone(),
        };
        let goal_stmt = goal.statement;
        TacticResult::Subgoals(
            vec![base_goal, step_goal],
            Box::new(move |proofs| {
                if proofs.len() == 2 {
                    Proof::Induction {
                        prop: goal_stmt,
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

fn create_base_case(goal: ExprId, interner: &mut Interner) -> ExprId {
    // Extract the property P from a forall statement: ∀ n : ℕ, P(n)
    // Base case: P(0)
    let goal_expr = interner.get(goal).clone();
    match goal_expr {
        Expr::Fun(sym, args) if symbol_str(sym) == "∀" || symbol_str(sym) == "forall" => {
            // Forall: (∀ x, P(x)) - args[0] is variable (Expr::Var), args[1] is body
            if args.len() >= 2 {
                // Extract SymbolId from the variable expression
                let var_expr = interner.get(args[0]);
                let var_sym = match var_expr {
                    Expr::Var(s) => *s,
                    _ => return goal, // Not a variable
                };
                let body = args[1];
                // Substitute var with 0 in body
                let mut builder = ExprBuilder::new(interner);
                let zero = builder.int(0);
                substitute_var(interner, body, var_sym, zero)
            } else {
                goal
            }
        }
        Expr::Fun(sym, args) if symbol_str(sym) == "→" || symbol_str(sym) == "implies" => {
            // Implication: A → B, base case is B with assumptions
            goal
        }
        _ => goal,
    }
}

fn create_inductive_step(goal: ExprId, interner: &mut Interner) -> ExprId {
    // Create inductive step: P(n) → P(n+1)
    let goal_expr = interner.get(goal).clone();
    match goal_expr {
        Expr::Fun(sym, args) if symbol_str(sym) == "∀" || symbol_str(sym) == "forall" => {
            if args.len() >= 2 {
                // Extract SymbolId from the variable expression
                let var_expr = interner.get(args[0]);
                let var_sym = match var_expr {
                    Expr::Var(s) => *s,
                    _ => return goal, // Not a variable
                };
                let body = args[1];
                // Create a builder to construct expressions
                let mut builder = ExprBuilder::new(interner);
                // Create implication: P(n) → P(n+1)
                let n_var = builder.var(var_sym);
                let one = builder.int(1);
                let n_plus_1 = builder.add(&[n_var, one]);
                let p_n = substitute_var_inner(&mut builder, body, var_sym, n_var);
                let p_n_plus_1 = substitute_var_inner(&mut builder, body, var_sym, n_plus_1);
                let implies_sym = builder.symbol("→");
                builder.fun(implies_sym, &[p_n, p_n_plus_1])
            } else {
                goal
            }
        }
        _ => goal,
    }
}

/// Substitute a variable with an expression in a term
fn substitute_var(interner: &mut Interner, expr: ExprId, var: SymbolId, replacement: ExprId) -> ExprId {
    let mut builder = ExprBuilder::new(interner);
    substitute_var_inner(&mut builder, expr, var, replacement)
}

/// Internal helper for variable substitution (builder passed explicitly to avoid reborrowing)
fn substitute_var_inner(builder: &mut ExprBuilder, expr: ExprId, var: SymbolId, replacement: ExprId) -> ExprId {
    let interner = builder.interner();
    let expr_node = interner.get(expr).clone();
    match expr_node {
        Expr::Var(sym) if sym == var => replacement,
        Expr::Var(_) => expr,
        Expr::Int(_) | Expr::Rat(_) | Expr::Float(_) => expr,
        Expr::Add(args) => {
            let new_args: Vec<ExprId> = args.iter()
                .map(|a| substitute_var_inner(builder, *a, var, replacement))
                .collect();
            builder.add(&new_args)
        }
        Expr::Mul(args) => {
            let new_args: Vec<ExprId> = args.iter()
                .map(|a| substitute_var_inner(builder, *a, var, replacement))
                .collect();
            builder.mul(&new_args)
        }
        Expr::Pow(base, exp) => {
            let new_base = substitute_var_inner(builder, base, var, replacement);
            let new_exp = substitute_var_inner(builder, exp, var, replacement);
            builder.pow(new_base, new_exp)
        }
        Expr::Neg(e) => {
            let new_e = substitute_var_inner(builder, e, var, replacement);
            builder.neg(new_e)
        }
        Expr::Sub(a, b) => {
            let new_a = substitute_var_inner(builder, a, var, replacement);
            let new_b = substitute_var_inner(builder, b, var, replacement);
            builder.sub(new_a, new_b)
        }
        Expr::Div(a, b) => {
            let new_a = substitute_var_inner(builder, a, var, replacement);
            let new_b = substitute_var_inner(builder, b, var, replacement);
            builder.div(new_a, new_b)
        }
        Expr::Fun(name, args) => {
            let new_args: Vec<ExprId> = args.iter()
                .map(|a| substitute_var_inner(builder, *a, var, replacement))
                .collect();
            builder.fun(name, &new_args)
        }
        Expr::Deriv(e, v) => {
            let new_e = substitute_var_inner(builder, e, var, replacement);
            // Don't substitute bound variable (avoid variable capture)
            builder.deriv(new_e, v)
        }
        Expr::Integral(e, v, lo, hi) => {
            let new_e = substitute_var_inner(builder, e, var, replacement);
            // Don't substitute bound variable (avoid variable capture)
            let new_lo = lo.map(|l| substitute_var_inner(builder, l, var, replacement));
            let new_hi = hi.map(|h| substitute_var_inner(builder, h, var, replacement));
            builder.integral(new_e, v, new_lo, new_hi)
        }
        Expr::Limit(e, v, p, d) => {
            let new_e = substitute_var_inner(builder, e, var, replacement);
            // Don't substitute bound variable (avoid variable capture)
            let new_p = substitute_var_inner(builder, p, var, replacement);
            builder.limit(new_e, v, new_p, d)
        }
        Expr::Matrix(rows) => {
            let new_rows: Vec<Vec<ExprId>> = rows.iter()
                .map(|row| row.iter()
                    .map(|e| substitute_var_inner(builder, *e, var, replacement))
                    .collect())
                .collect();
            builder.intern(Expr::Matrix(new_rows))
        }
        Expr::Piecewise(pairs) => {
            let new_pairs: Vec<(ExprId, ExprId)> = pairs.iter()
                .map(|(c, e)| {
                    let new_c = substitute_var_inner(builder, *c, var, replacement);
                    let new_e = substitute_var_inner(builder, *e, var, replacement);
                    (new_c, new_e)
                })
                .collect();
            builder.intern(Expr::Piecewise(smallvec::SmallVec::from_vec(new_pairs)))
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
        // Case analysis splits a ∨/∧ goal into its components.
        let interner = &mut state.interner;
        let goal_stmt = goal.statement;
        let is_disj = matches!(interner.get(goal_stmt), Expr::Fun(sym, args)
            if (symbol_str(*sym) == "∨" || symbol_str(*sym) == "or"
                || symbol_str(*sym) == "∧" || symbol_str(*sym) == "and") && args.len() >= 2);
        if !is_disj {
            return TacticResult::Failed(
                "cases: goal is not a disjunction or conjunction".to_string(),
            );
        }
        let case1_stmt = create_case_1(goal_stmt, interner);
        let case2_stmt = create_case_2(goal_stmt, interner);
        let case1 = Goal {
            id: state.goals.len(),
            statement: case1_stmt,
            context: state.hypotheses.clone(),
        };
        let case2 = Goal {
            id: state.goals.len() + 1,
            statement: case2_stmt,
            context: state.hypotheses.clone(),
        };
        TacticResult::Subgoals(
            vec![case1, case2],
            Box::new(move |proofs| {
                if proofs.len() == 2 {
                    Proof::Cases {
                        expr: goal_stmt,
                        cases: vec![
                            (case1_stmt, proofs[0].clone()),
                            (case2_stmt, proofs[1].clone()),
                        ],
                    }
                } else {
                    Proof::Trivial
                }
            }),
        )
    }
}

fn create_case_1(goal: ExprId, interner: &Interner) -> ExprId {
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
        Expr::Var(sym) => {
            let name = symbol_str(*sym);
            if name.chars().next().map(|c| c.is_lowercase()).unwrap_or(false) {
                // Variable case analysis: x = 0 and x ≠ 0 (for natural numbers)
                // For now, return a simplified version
                goal
            } else {
                goal
            }
        }
        _ => goal,
    }
}

fn create_case_2(goal: ExprId, interner: &Interner) -> ExprId {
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
        let interner = &mut state.interner;

        // Collect hypotheses from state
        let hypotheses: Vec<ExprId> = state.hypotheses.values().copied().collect();

        // Call the actual linarith implementation
        let result = linarith(interner, goal.statement, &hypotheses);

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
        let interner = &mut state.interner;
        let result = ring_tactic(interner, goal.statement);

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
        let interner = &mut state.interner;
        let result = field_tactic(interner, goal.statement);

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
        let interner = &mut state.interner;
        let result = norm_num(interner, goal.statement);

        match result {
            Ok(proof) => TacticResult::Solved(proof),
            Err(e) => TacticResult::Failed(e),
        }
    }
}

/// Check if an expression is trivially true
fn is_trivially_true(interner: &chronos_core::Interner, expr: ExprId) -> bool {
    matches!(interner.get(expr), chronos_core::Expr::Int(n) if !n.is_zero())
        || matches!(interner.get(expr), chronos_core::Expr::Fun(sym, _) if symbol_str(*sym) == "true")
        || matches!(interner.get(expr), chronos_core::Expr::Fun(sym, args) if args.len() == 2 && symbol_str(*sym) == "=" && args[0] == args[1])
}

/// Trivial tactic - closes goal if it's trivially true
pub struct TrivialTactic;

impl Tactic for TrivialTactic {
    fn name(&self) -> &'static str {
        "trivial"
    }

    fn apply(&self, state: &mut TacticState, goal: &Goal) -> TacticResult {
        // The kernel's `trivial` proves only the literal proposition
        // `true`; other syntactically-true goals close via the Simp oracle.
        let interner = &state.interner;
        let is_true_lit = matches!(interner.get(goal.statement), Expr::Fun(sym, args)
            if args.is_empty() && symbol_str(*sym) == "true");
        if is_true_lit {
            TacticResult::Solved(Proof::Trivial)
        } else if is_trivially_true(interner, goal.statement) {
            TacticResult::Solved(Proof::Simp(goal.statement))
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

    fn apply(&self, state: &mut TacticState, goal: &Goal) -> TacticResult {
        // Close the goal only if it is literally one of the hypotheses.
        if state.hypotheses.values().any(|h| *h == goal.statement) {
            TacticResult::Solved(Proof::Assume(goal.statement))
        } else {
            TacticResult::Failed("assume: goal is not among the hypotheses".to_string())
        }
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
    use chronos_core::{Interner, ExprBuilder};
    use chronos_core::symbol::intern;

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
        let mut builder = ProofBuilder::new(crate::Kernel::new(Interner::new()));

        let x = intern("x");
        let y = intern("y");
        let eq = {
            let mut expr_builder = ExprBuilder::new(&mut builder.state_mut().interner);
            let vx = expr_builder.var(x);
            let vy = expr_builder.var(y);
            let expr = expr_builder.add(&[vx, vy]);
            let rhs = expr_builder.add(&[vy, vx]);
            expr_builder.fun(intern("="), &[expr, rhs])
        };

        builder.have("h1", eq);
        builder.goal(eq);

        // Test that we can add hypotheses and goals
        assert_eq!(builder.state().hypotheses.len(), 1);
        assert_eq!(builder.state().goals.len(), 1);
    }

    #[test]
    fn test_trivial_tactic() {
        let mut interner = Interner::new();
        let true_expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.fun(intern("true"), &[])
        };

        let trivial = TrivialTactic;
        let mut state = TacticState {
            goals: vec![Goal { id: 0, statement: true_expr, context: IndexMap::new() }],
            hypotheses: IndexMap::new(),
            variables: IndexMap::new(),
            interner,
        };

        let goal = state.goals[0].clone();
        let result = trivial.apply(&mut state, &goal);
        assert!(matches!(result, TacticResult::Solved(Proof::Trivial)));
    }
}