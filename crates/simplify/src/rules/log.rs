// Logarithmic rewrite rules.

use crate::MathRewrite;
use egg::rewrite as rw;

/// Logarithmic identities.
pub fn log_rules() -> Vec<MathRewrite> {
    vec![
        rw!("log-mul"; "(log (* ?x ?y))" => "(+ (log ?x) (log ?y))"),
        rw!("log-div"; "(log (/ ?x ?y))" => "(- (log ?x) (log ?y))"),
        rw!("log-pow"; "(log (^ ?x ?y))" => "(* ?y (log ?x))"),
        rw!("log-change-base"; "(log ?x ?y)" => "(/ (log ?x) (log ?y))"),
        rw!("log-exp"; "(log (exp ?x))" => "?x"),
        rw!("exp-log"; "(exp (log ?x))" => "?x"),
        rw!("log-1"; "(log 1)" => "0"),
        rw!("log-e"; "(log e)" => "1"),
        rw!("log-e-pow"; "(log (^ e ?x))" => "?x"),
        rw!("ln-def"; "(ln ?x)" => "(log ?x)"),
        rw!("ln-mul"; "(ln (* ?x ?y))" => "(+ (ln ?x) (ln ?y))"),
        rw!("ln-div"; "(ln (/ ?x ?y))" => "(- (ln ?x) (ln ?y))"),
        rw!("ln-pow"; "(ln (^ ?x ?y))" => "(* ?y (ln ?x))"),
        rw!("ln-exp"; "(ln (exp ?x))" => "?x"),
        rw!("exp-ln"; "(exp (ln ?x))" => "?x"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::ConstantFoldAnalysis;
    use crate::lang::MathLang;
    use egg::{EGraph, Runner};

    #[test]
    fn test_log_rules_compile() {
        let rules = log_rules();
        assert!(!rules.is_empty());

        let egraph: EGraph<MathLang, ConstantFoldAnalysis> = EGraph::default();
        let _runner = Runner::default().with_egraph(egraph).run(&rules);
    }
}
