// Exponential rewrite rules.

use crate::MathRewrite;
use egg::rewrite as rw;

/// Exponential identities.
pub fn exp_rules() -> Vec<MathRewrite> {
    vec![
        rw!("exp-add"; "(exp (+ ?x ?y))" => "(* (exp ?x) (exp ?y))"),
        rw!("exp-sub"; "(exp (- ?x ?y))" => "(/ (exp ?x) (exp ?y))"),
        rw!("exp-mul"; "(exp (* ?x ?y))" => "(^ (exp ?x) ?y)"),
        rw!("exp-0"; "(exp 0)" => "1"),
        rw!("exp-1"; "(exp 1)" => "e"),
        rw!("exp-neg"; "(exp (- ?x))" => "(/ 1 (exp ?x))"),
        rw!("exp-log"; "(exp (log ?x))" => "?x"),
        rw!("log-exp"; "(log (exp ?x))" => "?x"),
        // Euler's formula (`i` is `Var("i")`)
        rw!("euler"; "(exp (* i ?x))" => "(+ (cos ?x) (* i (sin ?x)))"),
        rw!("euler-neg"; "(exp (* -i ?x))" => "(+ (cos ?x) (* -i (sin ?x)))"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::ConstantFoldAnalysis;
    use crate::lang::MathLang;
    use egg::{EGraph, Runner};

    #[test]
    fn test_exp_rules_compile() {
        let rules = exp_rules();
        assert!(!rules.is_empty());

        let egraph: EGraph<MathLang, ConstantFoldAnalysis> = EGraph::default();
        let _runner = Runner::default().with_egraph(egraph).run(&rules);
    }
}
