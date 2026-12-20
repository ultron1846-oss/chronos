// Logarithmic rewrite rules

use egg::{rewrite as rw, Rewrite};
use chronos_core::Expr;

/// Logarithmic identities
pub fn log_rules() -> Vec<Rewrite<Expr, ()>> {
    vec![
        // Product rule
        rw!("log-mul"; "(log (* ?x ?y))" => "(+ (log ?x) (log ?y))"),

        // Quotient rule
        rw!("log-div"; "(log (/ ?x ?y))" => "(- (log ?x) (log ?y))"),

        // Power rule
        rw!("log-pow"; "(log (^ ?x ?y))" => "(* ?y (log ?x))"),

        // Change of base
        rw!("log-change-base"; "(log ?x ?y)" => "(/ (log ?x) (log ?y))"),

        // Inverse properties
        rw!("log-exp"; "(log (exp ?x))" => "?x"),
        rw!("exp-log"; "(exp (log ?x))" => "?x"),

        // Special values
        rw!("log-1"; "(log 1)" => "0"),
        rw!("log-e"; "(log e)" => "1"),
        rw!("log-e-pow"; "(log (^ e ?x))" => "?x"),

        // ln aliases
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
    use egg::{EGraph, Runner};
    use chronos_core::Expr;

    #[test]
    fn test_log_rules_compile() {
        let rules = log_rules();
        assert!(!rules.is_empty());

        let mut egraph: EGraph<Expr, ()> = EGraph::default();
        let _runner = Runner::default().with_egraph(egraph).run(&rules);
    }
}