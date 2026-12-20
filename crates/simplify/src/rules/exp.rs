// Exponential rewrite rules

use egg::{rewrite as rw, Rewrite};
use chronos_core::Expr;

/// Exponential identities
pub fn exp_rules() -> Vec<Rewrite<Expr, ()>> {
    vec![
        // Product rule
        rw!("exp-add"; "(exp (+ ?x ?y))" => "(* (exp ?x) (exp ?y))"),

        // Quotient rule
        rw!("exp-sub"; "(exp (- ?x ?y))" => "(/ (exp ?x) (exp ?y))"),

        // Power rule
        rw!("exp-mul"; "(exp (* ?x ?y))" => "(^ (exp ?x) ?y)"),

        // Special values
        rw!("exp-0"; "(exp 0)" => "1"),
        rw!("exp-1"; "(exp 1)" => "e"),

        // Negative exponent
        rw!("exp-neg"; "(exp (- ?x))" => "(/ 1 (exp ?x))"),

        // Logarithm inverse
        rw!("exp-log"; "(exp (log ?x))" => "?x"),
        rw!("log-exp"; "(log (exp ?x))" => "?x"),

        // Euler's formula (complex)
        rw!("euler"; "(exp (* i ?x))" => "(+ (cos ?x) (* i (sin ?x)))"),
        rw!("euler-neg"; "(exp (* -i ?x))" => "(+ (cos ?x) (* -i (sin ?x)))"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use egg::{EGraph, Runner};
    use chronos_core::Expr;

    #[test]
    fn test_exp_rules_compile() {
        let rules = exp_rules();
        assert!(!rules.is_empty());

        let mut egraph: EGraph<Expr, ()> = EGraph::default();
        let _runner = Runner::default().with_egraph(egraph).run(&rules);
    }
}