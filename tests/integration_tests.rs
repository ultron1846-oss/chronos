// Integration tests for Chronos

use chronos_core::{Interner, ExprBuilder, ExprId, to_ascii, to_latex};
use chronos_core::symbol::intern;
use chronos_parser::{parse_auto, parse_latex, parse_ascii};
use chronos_simplify::Simplifier;
use chronos_calculus::{differentiate, integrate, taylor_series, IntegralResult};
use chronos_polynomial::{expr_to_poly, groebner_basis, TermOrder};
use chronos_proof::{Kernel, Proof, TacticInterpreter, ProofBuilder, parse_tactic_script};
use chronos_verify::{verify_proof, ProofChecker, CrossChecker, CrossCheckConfig};
use std::sync::Arc;

#[test]
fn test_full_pipeline_parse_simplify() {
    let mut interner = Interner::new();

    // Parse
    let expr = parse_auto(&mut interner, "x + 0").unwrap();
    assert_eq!(to_ascii(&interner, expr), "x + 0");

    // Simplify
    let mut simplifier = Simplifier::new(Arc::new(interner));
    let simplified = simplifier.simplify(expr).unwrap();
    assert_eq!(to_ascii(simplifier.interner.as_ref(), simplified), "x");
}

#[test]
fn test_differentiation_chain() {
    let mut interner = Interner::new();
    let expr = parse_auto(&mut interner, "sin(x^2)").unwrap();
    let x = intern("x");

    let deriv = differentiate(&mut interner, expr, x);
    let ascii = to_ascii(&interner, deriv);
    // Should be 2*x*cos(x^2)
    assert!(ascii.contains("2"));
    assert!(ascii.contains("x"));
    assert!(ascii.contains("cos"));
}

#[test]
fn test_integration_basic() {
    let mut interner = Interner::new();
    let x = intern("x");

    // ∫ x dx
    let expr = interner.intern(chronos_core::Expr::Var(x));
    let result = integrate(&mut interner, expr, x);

    match result {
        IntegralResult::Elementary(e) => {
            let ascii = to_ascii(&interner, e);
            assert!(ascii.contains("x"));
            assert!(ascii.contains("2")); // x^2/2
        }
        _ => panic!("Expected elementary result"),
    }
}

#[test]
fn test_series_expansion() {
    let mut interner = Interner::new();
    let x = intern("x");
    let expr = parse_auto(&mut interner, "exp(x)").unwrap();
    let center = parse_auto(&mut interner, "0").unwrap();

    let mut series = taylor_series(&mut interner, expr, x, center, 4);
    let poly = series.to_polynomial();

    let ascii = to_ascii(&interner, poly);
    // exp(x) = 1 + x + x^2/2 + x^3/6 + x^4/24
    assert!(ascii.contains("1"));
    assert!(ascii.contains("x"));
}

#[test]
fn test_groebner_basis() {
    let mut interner = Interner::new();
    let x = intern("x");
    let y = intern("y");

    let exprs = vec![
        parse_auto(&mut interner, "x^2 + y^2 - 1").unwrap(),
        parse_auto(&mut interner, "x - y").unwrap(),
    ];

    let vars = vec![x, y];
    let gb = groebner_basis(&mut interner, &exprs, &vars, TermOrder::GradedRevLex);

    assert!(!gb.is_empty());
    for poly in &gb {
        let ascii = to_ascii(&interner, *poly);
        println!("GB: {}", ascii);
    }
}

#[test]
fn test_proof_kernel() {
    let interner = Interner::new();
    let mut kernel = Kernel::new(interner);

    // Trivial proof
    let proof = Proof::Trivial;
    let result = kernel.check(&proof);
    assert!(result.is_ok());
}

#[test]
fn test_proof_builder() {
    let interner = Interner::new();
    let kernel = Kernel::new(interner);
    let mut interp = TacticInterpreter::new(kernel);

    let mut builder = ProofBuilder::new(interp.kernel().clone());
    let x = intern("x");
    let _ = x;
    let goal = parse_auto(&mut builder.state_mut().interner, "x = x").unwrap();
    builder.goal(goal);

    let result = builder.tactic("trivial", vec![]);
    assert!(result.is_ok());

    let proof = builder.done();
    assert!(proof.is_ok());
}

#[test]
fn test_tactic_script_parsing() {
    let script = "rw [h1, h2]; simp [h3]; linarith";
    let parsed = parse_tactic_script(script);
    assert_eq!(parsed.len(), 3);
    assert_eq!(parsed[0].0, "rw");
    assert_eq!(parsed[1].0, "simp");
    assert_eq!(parsed[2].0, "linarith");
}

#[test]
fn test_proof_checker() {
    let mut interner = Interner::new();
    let checker = ProofChecker::new();
    let proof = Proof::Trivial;

    let result = checker.check(&mut interner, &proof);
    assert!(result.is_ok());
}

#[test]
fn test_cross_check_config() {
    let config = CrossCheckConfig::default();
    assert!(!config.external_systems.is_empty());
}

#[test]
fn test_serialize_roundtrip() {
    let mut interner = Interner::new();
    let mut builder = ExprBuilder::new(&mut interner);

    let x = intern("x");
    let expr = builder.add(&[builder.int(1), builder.var(x)]);

    let bundle = chronos_core::serialize::serialize_expr(&interner, expr);
    let json = bundle.to_json();

    let bundle2 = chronos_core::serialize::ExprBundle::from_json(&json).unwrap();
    let (new_interner, new_root) = chronos_core::serialize::deserialize_expr(&bundle2);

    assert_eq!(to_ascii(&interner, expr), to_ascii(&new_interner, new_root));
}

#[test]
fn test_bincode_roundtrip() {
    let mut interner = Interner::new();
    let mut builder = ExprBuilder::new(&mut interner);

    let x = intern("x");
    let expr = builder.mul(&[builder.int(2), builder.var(x)]);

    let bundle = chronos_core::serialize::serialize_expr(&interner, expr);
    let bytes = bundle.to_bincode();

    let bundle2 = chronos_core::serialize::ExprBundle::from_bincode(&bytes).unwrap();
    let (new_interner, new_root) = chronos_core::serialize::deserialize_expr(&bundle2);

    assert_eq!(to_ascii(&interner, expr), to_ascii(&new_interner, new_root));
}

#[test]
fn test_latex_output() {
    let mut interner = Interner::new();
    let mut builder = ExprBuilder::new(&mut interner);

    let x = intern("x");
    let expr = builder.add(&[builder.int(1), builder.var(x)]);

    let latex = to_latex(&interner, expr);
    assert!(latex.contains("1"));
    assert!(latex.contains("x"));
    assert!(latex.contains("+"));
}

#[test]
fn test_mathml_output() {
    let mut interner = Interner::new();
    let mut builder = ExprBuilder::new(&mut interner);

    let x = intern("x");
    let expr = builder.mul(&[builder.int(2), builder.var(x)]);

    let mathml = to_mathml(&interner, expr);
    assert!(mathml.contains("<mn>2</mn>"));
    assert!(mathml.contains("<mi>x</mi>"));
}