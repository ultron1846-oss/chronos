// Ring/field rewrite rules (associativity, commutativity,
// distributivity, identities, powers). Patterns are binary because
// `MathLang` is binary; the original n-ary patterns were adapted
// (e.g. `(* 2 (sin ?x) (cos ?x))` became `(* (* 2 (sin ?x)) (cos ?x))`).
// Numeric constant folding is NOT done here — the `ConstantFoldAnalysis`
// in `analysis.rs` folds constants and materializes the results.

use crate::analysis::is_not_zero;
use crate::MathRewrite;
use egg::rewrite as rw;

/// Ring theory rewrite rules.
pub fn ring_rules() -> Vec<MathRewrite> {
    vec![
        // Commutativity / associativity: saturation terminates because
        // both orientations land in the same e-class.
        rw!("comm-add"; "(+ ?a ?b)" => "(+ ?b ?a)"),
        rw!("comm-mul"; "(* ?a ?b)" => "(* ?b ?a)"),
        rw!("assoc-add"; "(+ ?a (+ ?b ?c))" => "(+ (+ ?a ?b) ?c)"),
        rw!("assoc-mul"; "(* ?a (* ?b ?c))" => "(* (* ?a ?b) ?c)"),

        // Identities
        rw!("add-zero"; "(+ ?a 0)" => "?a"),
        rw!("zero-add"; "(+ 0 ?a)" => "?a"),
        rw!("mul-one"; "(* ?a 1)" => "?a"),
        rw!("one-mul"; "(* 1 ?a)" => "?a"),
        rw!("mul-zero"; "(* ?a 0)" => "0"),
        rw!("zero-mul"; "(* 0 ?a)" => "0"),

        // Inverses
        rw!("add-inv"; "(+ ?a (- ?a))" => "0"),
        rw!("cancel-sub"; "(- ?a ?a)" => "0"),

        // Distributivity
        rw!("distribute"; "(* ?a (+ ?b ?c))" => "(+ (* ?a ?b) (* ?a ?c))"),
        rw!("distribute-r"; "(* (+ ?a ?b) ?c)" => "(+ (* ?a ?c) (* ?b ?c))"),

        // Negation
        rw!("neg-neg"; "(- (- ?a))" => "?a"),
        rw!("neg-add"; "(- (+ ?a ?b))" => "(+ (- ?a) (- ?b))"),
        rw!("neg-mul"; "(- (* ?a ?b))" => "(* (- ?a) ?b)"),

        // Canonical forms
        rw!("sub-canon"; "(- ?a ?b)" => "(+ ?a (- ?b))"),
        rw!("div-canon"; "(/ ?a ?b)" => "(* ?a (^ ?b -1))" if is_not_zero("?b")),
    ]
}

/// Field theory rewrite rules (ring + inverses and powers).
pub fn field_rules() -> Vec<MathRewrite> {
    let mut rules = ring_rules();
    rules.extend(vec![
        rw!("mul-inv"; "(* ?a (^ ?a -1))" => "1" if is_not_zero("?a")),
        rw!("cancel-div"; "(/ ?a ?a)" => "1" if is_not_zero("?a")),
        rw!("pow-recip"; "(^ ?x -1)" => "(/ 1 ?x)" if is_not_zero("?x")),
        rw!("pow-zero"; "(^ ?a 0)" => "1" if is_not_zero("?a")),
        rw!("pow-one"; "(^ ?a 1)" => "?a"),
        rw!("pow-mul"; "(^ (^ ?a ?b) ?c)" => "(^ ?a (* ?b ?c))"),
        rw!("pow-add"; "(^ ?a (+ ?b ?c))" => "(* (^ ?a ?b) (^ ?a ?c))"),
        rw!("pow-mul-base"; "(^ (* ?a ?b) ?c)" => "(* (^ ?a ?c) (^ ?b ?c))"),
        rw!("pow-neg"; "(^ ?a (- ?b))" => "(/ 1 (^ ?a ?b))"),
    ]);
    rules
}

/// Pattern-based constant evaluations (general numeric folding is
/// handled by the analysis; these cover transcendental constants).
pub fn constant_rules() -> Vec<MathRewrite> {
    vec![
        rw!("const-sin-0"; "(sin 0)" => "0"),
        rw!("const-cos-0"; "(cos 0)" => "1"),
        rw!("const-exp-0"; "(exp 0)" => "1"),
        rw!("const-log-1"; "(log 1)" => "0"),
        rw!("const-sqrt-0"; "(sqrt 0)" => "0"),
        rw!("const-sqrt-1"; "(sqrt 1)" => "1"),
    ]
}

/// All core simplification rules combined.
pub fn all_rules() -> Vec<MathRewrite> {
    let mut rules = Vec::new();
    rules.extend(field_rules());
    rules.extend(constant_rules());
    rules.extend(crate::rules::trig::trig_rules());
    rules.extend(crate::rules::log::log_rules());
    rules.extend(crate::rules::exp::exp_rules());
    rules
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::ConstantFoldAnalysis;
    use crate::lang::MathLang;
    use egg::{EGraph, Runner};

    #[test]
    fn test_ring_rules_compile() {
        let rules = ring_rules();
        assert!(!rules.is_empty());

        let egraph: EGraph<MathLang, ConstantFoldAnalysis> = EGraph::default();
        let _runner = Runner::default().with_egraph(egraph).run(&rules);
    }

    #[test]
    fn test_all_rules_compile() {
        let rules = all_rules();
        assert!(!rules.is_empty());
    }
}
