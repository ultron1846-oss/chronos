// Special function rewrite rules.
//
// Dropped from the original set as unsound or invalid:
//   * `gamma-func` (`(gamma ?x) => ?x` is false),
//   * `min-comm` / `max-comm` (pure churn),
// and the broken n-ary RHS strings were re-parenthesized to binary.

use crate::analysis::is_int;
use crate::MathRewrite;
use egg::rewrite as rw;

/// Special function identities (opt-in via `enable_special`).
pub fn special_rules() -> Vec<MathRewrite> {
    vec![
        // Hyperbolic functions
        rw!("sinh-def"; "(sinh ?x)" => "(/ (- (exp ?x) (exp (- ?x))) 2)"),
        rw!("cosh-def"; "(cosh ?x)" => "(/ (+ (exp ?x) (exp (- ?x))) 2)"),
        rw!("tanh-def"; "(tanh ?x)"
            => "(/ (- (exp ?x) (exp (- ?x))) (+ (exp ?x) (exp (- ?x))))"),
        rw!("sinh-identity"; "(- (^ (cosh ?x) 2) (^ (sinh ?x) 2))" => "1"),

        // Inverse hyperbolic
        rw!("asinh-def"; "(asinh ?x)" => "(log (+ ?x (sqrt (+ (^ ?x 2) 1))))"),
        rw!("acosh-def"; "(acosh ?x)" => "(log (+ ?x (sqrt (- (^ ?x 2) 1))))"),
        rw!("atanh-def"; "(atanh ?x)"
            => "(/ (log (/ (+ 1 ?x) (- 1 ?x))) 2)"),

        // Gamma function
        rw!("gamma-plus1"; "(gamma (+ ?x 1))" => "(* ?x (gamma ?x))"),
        rw!("gamma-half"; "(gamma (/ 1 2))" => "(sqrt pi)"),

        // Beta function
        rw!("beta-def"; "(beta ?x ?y)"
            => "(/ (* (gamma ?x) (gamma ?y)) (gamma (+ ?x ?y)))"),

        // Factorial
        rw!("fact-def"; "(fact ?n)" => "(gamma (+ ?n 1))"),
        rw!("fact-rec"; "(fact (+ ?n 1))" => "(* (+ ?n 1) (fact ?n))"),

        // Absolute value
        rw!("abs-sq"; "(^ (abs ?x) 2)" => "(^ ?x 2)"),
        rw!("abs-mul"; "(abs (* ?x ?y))" => "(* (abs ?x) (abs ?y))"),
        rw!("abs-div"; "(abs (/ ?x ?y))" => "(/ (abs ?x) (abs ?y))"),

        // Sign function
        rw!("sign-def"; "(sign ?x)" => "(/ ?x (abs ?x))"),
        rw!("sign-abs"; "(* (sign ?x) (abs ?x))" => "?x"),

        // Floor/ceiling of known integers
        rw!("floor-int"; "(floor ?n)" => "?n" if is_int("?n")),
        rw!("ceil-int"; "(ceil ?n)" => "?n" if is_int("?n")),

        // Min/max idempotence
        rw!("min-id"; "(min ?x ?x)" => "?x"),
        rw!("max-id"; "(max ?x ?x)" => "?x"),

        // Square root
        rw!("sqrt-sq"; "(sqrt (^ ?x 2))" => "(abs ?x)"),
        rw!("sq-sqrt"; "(^ (sqrt ?x) 2)" => "?x"),
        rw!("sqrt-mul"; "(sqrt (* ?x ?y))" => "(* (sqrt ?x) (sqrt ?y))"),
        rw!("sqrt-div"; "(sqrt (/ ?x ?y))" => "(/ (sqrt ?x) (sqrt ?y))"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::ConstantFoldAnalysis;
    use crate::lang::MathLang;
    use egg::{EGraph, Runner};

    #[test]
    fn test_special_rules_compile() {
        let rules = special_rules();
        assert!(!rules.is_empty());

        let egraph: EGraph<MathLang, ConstantFoldAnalysis> = EGraph::default();
        let _runner = Runner::default().with_egraph(egraph).run(&rules);
    }
}
