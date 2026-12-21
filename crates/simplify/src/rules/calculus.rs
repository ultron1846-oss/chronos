// Calculus rewrite rules (derivatives, definite integrals).
//
// Conditions are real egg conditions over the constant-folding
// analysis (the original stub predicates always returned `false`):
//   * `is_const_or_distinct_var(c, x)` — `c` does not depend on the
//     differentiation variable `x`;
//   * `is_sym(x)` — `x` is a variable leaf class;
//   * `is_const(n)` — `n` is a known numeric constant.

use crate::analysis::{
    is_const, is_const_not_neg_one, is_const_or_distinct_var, is_sym,
};
use crate::MathRewrite;
use egg::rewrite as rw;

/// Calculus rewrite rules (opt-in via `enable_calculus`).
pub fn calculus_rules() -> Vec<MathRewrite> {
    vec![
        // --- Derivative rules ---
        rw!("deriv-const"; "(deriv ?c ?x)" => "0"
            if is_const_or_distinct_var("?c", "?x") if is_sym("?x")),
        rw!("deriv-var"; "(deriv ?x ?x)" => "1" if is_sym("?x")),
        rw!("deriv-sum"; "(deriv (+ ?f ?g) ?x)"
            => "(+ (deriv ?f ?x) (deriv ?g ?x))"),
        rw!("deriv-diff"; "(deriv (- ?f ?g) ?x)"
            => "(- (deriv ?f ?x) (deriv ?g ?x))"),
        rw!("deriv-const-mul"; "(deriv (* ?c ?f) ?x)"
            => "(* ?c (deriv ?f ?x))"
            if is_const_or_distinct_var("?c", "?x") if is_sym("?x")),
        rw!("deriv-prod"; "(deriv (* ?f ?g) ?x)"
            => "(+ (* (deriv ?f ?x) ?g) (* ?f (deriv ?g ?x)))"),
        rw!("deriv-quot"; "(deriv (/ ?f ?g) ?x)"
            => "(/ (- (* (deriv ?f ?x) ?g) (* ?f (deriv ?g ?x))) (^ ?g 2))"),
        rw!("deriv-pow-const"; "(deriv (^ ?f ?n) ?x)"
            => "(* (* ?n (^ ?f (- ?n 1))) (deriv ?f ?x))"
            if is_const("?n")),

        // Chain rule
        rw!("deriv-chain-sin"; "(deriv (sin ?f) ?x)"
            => "(* (cos ?f) (deriv ?f ?x))"),
        rw!("deriv-chain-cos"; "(deriv (cos ?f) ?x)"
            => "(* (- (sin ?f)) (deriv ?f ?x))"),
        rw!("deriv-chain-tan"; "(deriv (tan ?f) ?x)"
            => "(* (^ (sec ?f) 2) (deriv ?f ?x))"),
        rw!("deriv-chain-exp"; "(deriv (exp ?f) ?x)"
            => "(* (exp ?f) (deriv ?f ?x))"),
        rw!("deriv-chain-log"; "(deriv (log ?f) ?x)"
            => "(/ (deriv ?f ?x) ?f)"),
        rw!("deriv-chain-sqrt"; "(deriv (sqrt ?f) ?x)"
            => "(/ (deriv ?f ?x) (* 2 (sqrt ?f)))"),

        // Direct trig derivatives (variable itself)
        rw!("deriv-sin"; "(deriv (sin ?x) ?x)" => "(cos ?x)"),
        rw!("deriv-cos"; "(deriv (cos ?x) ?x)" => "(- (sin ?x))"),
        rw!("deriv-tan"; "(deriv (tan ?x) ?x)" => "(^ (sec ?x) 2)"),
        rw!("deriv-asin"; "(deriv (asin ?x) ?x)"
            => "(/ 1 (sqrt (- 1 (^ ?x 2))))"),
        rw!("deriv-acos"; "(deriv (acos ?x) ?x)"
            => "(- (/ 1 (sqrt (- 1 (^ ?x 2)))))"),
        rw!("deriv-atan"; "(deriv (atan ?x) ?x)"
            => "(/ 1 (+ 1 (^ ?x 2)))"),

        // Direct exp/log/sqrt derivatives
        rw!("deriv-exp"; "(deriv (exp ?x) ?x)" => "(exp ?x)"),
        rw!("deriv-log"; "(deriv (log ?x) ?x)" => "(/ 1 ?x)"),
        rw!("deriv-sqrt"; "(deriv (sqrt ?x) ?x)" => "(/ 1 (* 2 (sqrt ?x)))"),

        // --- Definite integral rules ---
        rw!("integral-const"; "(integral ?c ?x ?a ?b)"
            => "(* ?c (- ?b ?a))"
            if is_const_or_distinct_var("?c", "?x") if is_sym("?x")),
        rw!("integral-var"; "(integral ?x ?x ?a ?b)"
            => "(/ (- (^ ?b 2) (^ ?a 2)) 2)" if is_sym("?x")),
        rw!("integral-sum"; "(integral (+ ?f ?g) ?x ?a ?b)"
            => "(+ (integral ?f ?x ?a ?b) (integral ?g ?x ?a ?b))"),
        rw!("integral-const-mul"; "(integral (* ?c ?f) ?x ?a ?b)"
            => "(* ?c (integral ?f ?x ?a ?b))"
            if is_const_or_distinct_var("?c", "?x") if is_sym("?x")),
        rw!("integral-pow"; "(integral (^ ?x ?n) ?x ?a ?b)"
            => "(/ (- (^ ?b (+ ?n 1)) (^ ?a (+ ?n 1))) (+ ?n 1))"
            if is_const_not_neg_one("?n") if is_sym("?x")),
        rw!("integral-1/x"; "(integral (/ 1 ?x) ?x ?a ?b)"
            => "(- (log ?b) (log ?a))"),
        rw!("integral-exp"; "(integral (exp ?x) ?x ?a ?b)"
            => "(- (exp ?b) (exp ?a))"),
        rw!("integral-sin"; "(integral (sin ?x) ?x ?a ?b)"
            => "(- (cos ?a) (cos ?b))"),
        rw!("integral-cos"; "(integral (cos ?x) ?x ?a ?b)"
            => "(- (sin ?b) (sin ?a))"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::ConstantFoldAnalysis;
    use crate::lang::MathLang;
    use egg::{EGraph, Runner};

    #[test]
    fn test_calculus_rules_compile() {
        let rules = calculus_rules();
        assert!(!rules.is_empty());

        let egraph: EGraph<MathLang, ConstantFoldAnalysis> = EGraph::default();
        let _runner = Runner::default().with_egraph(egraph).run(&rules);
    }
}
