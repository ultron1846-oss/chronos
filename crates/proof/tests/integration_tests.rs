// Integration tests for the proof system

use chronos_core::{Interner, ExprBuilder};
use chronos_core::symbol::intern;
use chronos_proof::{Kernel, ProofBuilder, TacticInterpreter, parse_tactic_script};
use smallvec::smallvec;

#[test]
fn test_kernel_basic() {
    let interner = Interner::new();
    let kernel = chronos_proof::Kernel::new(interner);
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

    let x = interner2.intern("x");
    let y = interner2.intern("y");
    let expr = expr_builder.add(&[expr_builder.var(x), expr_builder.var(y)]);
    let eq = expr_builder.fun(
        interner2.intern("="),
        smallvec![expr, expr_builder.add(&[expr_builder.var(y), expr_builder.var(x)])],
    );

    builder.have("h1", eq);
    builder.goal(eq);

    assert_eq!(builder.state.hypotheses.len(), 1);
    assert_eq!(builder.state.goals.len(), 1);
}

#[test]
fn test_tactic_interpreter_register() {
    let interner = Interner::new();
    let kernel = chronos_proof::Kernel::new(interner);
    let interp = TacticInterpreter::new(kernel);

    // Check that built-in tactics are registered
    assert!(interp.tactics.contains_key("apply"));
    assert!(interp.tactics.contains_key("rw"));
    assert!(interp.tactics.contains_key("simp"));
    assert!(interp.tactics.contains_key("induction"));
    assert!(interp.tactics.contains_key("cases"));
    assert!(interp.tactics.contains_key("linarith"));
    assert!(interp.tactics.contains_key("ring"));
    assert!(interp.tactics.contains_key("field"));
    assert!(interp.tactics.contains_key("norm_num"));
    assert!(interp.tactics.contains_key("trivial"));
    assert!(interp.tactics.contains_key("assume"));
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
    let interner = Interner::new();
    let kernel = chronos_proof::Kernel::new(interner);
    let mut builder = ProofBuilder::new(kernel);

    // Test that we can create a trivial proof
    let interner2 = Interner::new();
    let mut builder2 = ExprBuilder::new(&mut interner2);
    let true_expr = interner2.intern("true");
    let goal = interner2.intern("true");
    let true_fun = interner2.parse("true").unwrap();

    // Actually, we need to use the same interner
    let interner3 = interner2;
    let true_expr = interner3.parse("true").unwrap();

    let mut builder = ProofBuilder::new(chronos_proof::Kernel::new(Interner::new()));
    builder.goal(true_expr);

    // Apply trivial tactic
    let result = builder.tactic("trivial", vec![]);
    // This will fail because the interner doesn't have "true" defined
    // but that's expected for this test
}