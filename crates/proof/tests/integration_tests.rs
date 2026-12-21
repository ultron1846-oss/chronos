// Integration tests for the proof system

use chronos_core::{Interner, ExprBuilder};
use chronos_core::symbol::intern;
use chronos_proof::{Kernel, ProofBuilder, TacticInterpreter, parse_tactic_script};
use smallvec::smallvec;

#[test]
fn test_kernel_basic() {
    let interner = Interner::new();
    let mut kernel = chronos_proof::Kernel::new(interner);
    let proof = chronos_proof::Proof::Trivial;
    let result = kernel.check(&proof);
    assert!(result.is_ok());
}

#[test]
fn test_proof_builder_add_have_and_goal() {
    let interner = Interner::new();
    let kernel = chronos_proof::Kernel::new(interner);
    let mut builder = ProofBuilder::new(kernel);

    let mut interner2 = Interner::new();
    let mut expr_builder = ExprBuilder::new(&mut interner2);

    let x = intern("x");
    let y = intern("y");
    let vx = expr_builder.var(x);
    let vy = expr_builder.var(y);
    let expr = expr_builder.add(&[vx, vy]);
    let yx = expr_builder.add(&[vy, vx]);
    let eq = expr_builder.fun(
        intern("="),
        &[expr, yx],
    );

    builder.have("h1", eq);
    builder.goal(eq);

    assert_eq!(builder.state().hypotheses.len(), 1);
    assert_eq!(builder.state().goals.len(), 1);
}

#[test]
fn test_tactic_interpreter_register() {
    let interner = Interner::new();
    let kernel = chronos_proof::Kernel::new(interner);
    let interp = TacticInterpreter::new(kernel);

    // Check that built-in tactics are registered
    assert!(interp.has_tactic("apply"));
    assert!(interp.has_tactic("rw"));
    assert!(interp.has_tactic("simp"));
    assert!(interp.has_tactic("induction"));
    assert!(interp.has_tactic("cases"));
    assert!(interp.has_tactic("linarith"));
    assert!(interp.has_tactic("ring"));
    assert!(interp.has_tactic("field"));
    assert!(interp.has_tactic("norm_num"));
    assert!(interp.has_tactic("trivial"));
    assert!(interp.has_tactic("assume"));
}

#[test]
fn test_parse_tactic_script() {
    let script = "rw [h1, h2]; simp [h3]; linarith";
    let parsed = parse_tactic_script(script);
    assert_eq!(parsed.len(), 3);
    assert_eq!(parsed[0].0, "rw");
    assert_eq!(parsed[1].0, "simp");
    assert_eq!(parsed[2].0, "linarith");

    // Test with empty parts
    let script = "rw [h1]; ; simp [h2]";
    let parsed = parse_tactic_script(script);
    assert_eq!(parsed.len(), 2);
}

#[test]
fn test_proof_builder_trivial() {
    let mut builder = ProofBuilder::new(Kernel::new(Interner::new()));

    // Build the goal `true` in the builder's own interner so the ExprId is valid there.
    let true_expr = {
        let mut expr_builder = ExprBuilder::new(&mut builder.state_mut().interner);
        let sym = expr_builder.symbol("true");
        expr_builder.fun(sym, &[])
    };
    builder.goal(true_expr);

    let result = builder.tactic("trivial", vec![]);
    assert!(result.is_ok());
}

#[test]
fn test_proof_builder_ring_done() {
    // `ring` must produce a proof the kernel accepts for the recorded goal.
    let mut builder = ProofBuilder::new(Kernel::new(Interner::new()));
    let (x, y) = (intern("x"), intern("y"));
    let goal = {
        let mut b = ExprBuilder::new(&mut builder.state_mut().interner);
        let xv = b.var(x);
        let yv = b.var(y);
        let lhs = b.add(&[xv, yv]);
        let rhs = b.add(&[yv, xv]);
        b.fun(intern("="), &[lhs, rhs])
    };
    builder.goal(goal);
    builder.tactic("ring", vec![]).expect("ring should solve x + y = y + x");
    assert!(builder.done().is_ok());
}

#[test]
fn test_proof_builder_apply_assume_done() {
    // h : p -> q, hp : p ⊢ q  by apply + assume (modus ponens).
    let mut builder = ProofBuilder::new(Kernel::new(Interner::new()));
    let (p, q, imp) = {
        let mut b = ExprBuilder::new(&mut builder.state_mut().interner);
        let p = b.fun(intern("p"), &[]);
        let q = b.fun(intern("q"), &[]);
        let imp = b.fun(intern("->"), &[p, q]);
        (p, q, imp)
    };
    builder.have("h", imp);
    builder.have("hp", p);
    builder.goal(q);
    builder.tactic("apply", vec![]).expect("apply should leave subgoal p");
    builder.tactic("assume", vec![]).expect("assume should close p");
    assert!(builder.done().is_ok());
}

#[test]
fn test_proof_builder_rw_done() {
    // h1 : x = y, h2 : y = z ⊢ x = z  by rw [h1] then assume.
    let mut builder = ProofBuilder::new(Kernel::new(Interner::new()));
    let (h1, h2, goal) = {
        let mut b = ExprBuilder::new(&mut builder.state_mut().interner);
        let xv = b.var(intern("x"));
        let yv = b.var(intern("y"));
        let zv = b.var(intern("z"));
        let eq = intern("=");
        let h1 = b.fun(eq, &[xv, yv]);
        let h2 = b.fun(eq, &[yv, zv]);
        let goal = b.fun(eq, &[xv, zv]);
        (h1, h2, goal)
    };
    builder.have("h1", h1);
    builder.have("h2", h2);
    builder.goal(goal);
    builder.tactic("rw", vec![]).expect("rw should rewrite x to y");
    builder.tactic("assume", vec![]).expect("assume should close y = z");
    assert!(builder.done().is_ok());
}

#[test]
fn test_proof_builder_cases_done() {
    // ha : a, hb : b ⊢ a ∨ b  by cases + assume.
    let mut builder = ProofBuilder::new(Kernel::new(Interner::new()));
    let (a, b_id, goal) = {
        let mut b = ExprBuilder::new(&mut builder.state_mut().interner);
        let a = b.fun(intern("a"), &[]);
        let b_id = b.fun(intern("b"), &[]);
        let goal = b.fun(intern("∨"), &[a, b_id]);
        (a, b_id, goal)
    };
    builder.have("ha", a);
    builder.have("hb", b_id);
    builder.goal(goal);
    builder.tactic("cases", vec![]).expect("cases should split a ∨ b");
    builder.tactic("assume", vec![]).expect("assume should close a");
    builder.tactic("assume", vec![]).expect("assume should close b");
    assert!(builder.done().is_ok());
}

#[test]
fn test_proof_builder_run_script_ring() {
    // Full script path: builder.run_script kernel-checks before returning.
    let mut builder = ProofBuilder::new(Kernel::new(Interner::new()));
    let (x, y) = (intern("x"), intern("y"));
    let goal = {
        let mut b = ExprBuilder::new(&mut builder.state_mut().interner);
        let xv = b.var(x);
        let yv = b.var(y);
        let lhs = b.add(&[xv, yv]);
        let rhs = b.add(&[yv, xv]);
        b.fun(intern("="), &[lhs, rhs])
    };
    builder.goal(goal);
    builder.run_script("ring").expect("ring script should succeed");
    assert!(builder.done().is_ok());
}
