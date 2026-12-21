// Trigonometric rewrite rules (binary patterns).

use crate::MathRewrite;
use egg::rewrite as rw;

/// Trigonometric identities.
pub fn trig_rules() -> Vec<MathRewrite> {
    vec![
        // Pythagorean identities
        rw!("sin-sq-plus-cos-sq"; "(+ (^ (sin ?x) 2) (^ (cos ?x) 2))" => "1"),
        rw!("tan-sq-plus-1"; "(+ (^ (tan ?x) 2) 1)" => "(^ (sec ?x) 2)"),
        rw!("1-plus-cot-sq"; "(+ 1 (^ (cot ?x) 2))" => "(^ (csc ?x) 2)"),

        // Double angle (original n-ary RHS adapted to binary nesting;
        // the invalid `cos-double-alt1/alt2` forms were dropped)
        rw!("sin-double"; "(sin (* 2 ?x))" => "(* (* 2 (sin ?x)) (cos ?x))"),
        rw!("cos-double"; "(cos (* 2 ?x))" => "(- (^ (cos ?x) 2) (^ (sin ?x) 2))"),
        rw!("tan-double"; "(tan (* 2 ?x))" => "(/ (* 2 (tan ?x)) (- 1 (^ (tan ?x) 2)))"),

        // Half angle
        rw!("sin-half"; "(sin (/ ?x 2))" => "(sqrt (/ (- 1 (cos ?x)) 2))"),
        rw!("cos-half"; "(cos (/ ?x 2))" => "(sqrt (/ (+ 1 (cos ?x)) 2))"),

        // Sum/difference formulas
        rw!("sin-sum"; "(sin (+ ?x ?y))" => "(+ (* (sin ?x) (cos ?y)) (* (cos ?x) (sin ?y)))"),
        rw!("sin-diff"; "(sin (- ?x ?y))" => "(- (* (sin ?x) (cos ?y)) (* (cos ?x) (sin ?y)))"),
        rw!("cos-sum"; "(cos (+ ?x ?y))" => "(- (* (cos ?x) (cos ?y)) (* (sin ?x) (sin ?y)))"),
        rw!("cos-diff"; "(cos (- ?x ?y))" => "(+ (* (cos ?x) (cos ?y)) (* (sin ?x) (sin ?y)))"),
        rw!("tan-sum"; "(tan (+ ?x ?y))" => "(/ (+ (tan ?x) (tan ?y)) (- 1 (* (tan ?x) (tan ?y))))"),

        // Product-to-sum
        rw!("sin-cos-prod"; "(* (sin ?x) (cos ?y))" => "(/ (+ (sin (+ ?x ?y)) (sin (- ?x ?y))) 2)"),
        rw!("sin-sin-prod"; "(* (sin ?x) (sin ?y))" => "(/ (- (cos (- ?x ?y)) (cos (+ ?x ?y))) 2)"),
        rw!("cos-cos-prod"; "(* (cos ?x) (cos ?y))" => "(/ (+ (cos (- ?x ?y)) (cos (+ ?x ?y))) 2)"),

        // Periodicity (`pi` is `Var("pi")`)
        rw!("sin-period"; "(sin (+ ?x (* 2 pi)))" => "(sin ?x)"),
        rw!("cos-period"; "(cos (+ ?x (* 2 pi)))" => "(cos ?x)"),
        rw!("tan-period"; "(tan (+ ?x pi))" => "(tan ?x)"),

        // Symmetry
        rw!("sin-neg"; "(sin (- ?x))" => "(- (sin ?x))"),
        rw!("cos-neg"; "(cos (- ?x))" => "(cos ?x)"),
        rw!("tan-neg"; "(tan (- ?x))" => "(- (tan ?x))"),

        // Complementary angles
        rw!("sin-complement"; "(sin (- (/ pi 2) ?x))" => "(cos ?x)"),
        rw!("cos-complement"; "(cos (- (/ pi 2) ?x))" => "(sin ?x)"),
        rw!("tan-complement"; "(tan (- (/ pi 2) ?x))" => "(cot ?x)"),

        // Inverse trig
        rw!("asin-sin"; "(asin (sin ?x))" => "?x"),
        rw!("acos-cos"; "(acos (cos ?x))" => "?x"),
        rw!("atan-tan"; "(atan (tan ?x))" => "?x"),

        // Sec, csc, cot definitions
        rw!("sec-def"; "(sec ?x)" => "(/ 1 (cos ?x))"),
        rw!("csc-def"; "(csc ?x)" => "(/ 1 (sin ?x))"),
        rw!("cot-def"; "(cot ?x)" => "(/ (cos ?x) (sin ?x))"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::ConstantFoldAnalysis;
    use crate::lang::MathLang;
    use egg::{EGraph, Runner};

    #[test]
    fn test_trig_rules_compile() {
        let rules = trig_rules();
        assert!(!rules.is_empty());

        let egraph: EGraph<MathLang, ConstantFoldAnalysis> = EGraph::default();
        let _runner = Runner::default().with_egraph(egraph).run(&rules);
    }
}
