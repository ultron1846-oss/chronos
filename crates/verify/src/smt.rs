// SMT solver integration (Z3, CVC5) for WASM

use chronos_core::{Expr, ExprId, Interner, SymbolId};
use num_bigint::BigInt;
use num_rational::BigRational;
use std::collections::HashMap;

/// SMT solver backend
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtBackend {
    Z3,
    Cvc5,
    Mock,
}

/// SMT result
#[derive(Debug, Clone, PartialEq)]
pub enum SmtResult {
    Sat(Model),
    Unsat,
    Unknown(String),
}

/// Model from SMT solver
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub assignments: HashMap<SymbolId, SmtValue>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SmtValue {
    Int(BigInt),
    Rat(BigRational),
    Bool(bool),
    Real(f64),
}

/// SMT solver trait
pub trait SmtSolver: Send + Sync {
    fn name(&self) -> &'static str;
    fn check_sat(&self, constraints: &[SmtConstraint]) -> SmtResult;
    fn get_model(&self) -> Option<Model>;
    fn assert(&mut self, constraint: SmtConstraint);
    fn push(&mut self);
    fn pop(&mut self);
}

/// SMT constraint
#[derive(Debug, Clone)]
pub enum SmtConstraint {
    Assert(ExprId),
    AssertNot(ExprId),
    DeclareConst(SymbolId, Sort),
    DeclareFun(SymbolId, Vec<Sort>, Sort),
    DefineFun(SymbolId, Vec<(SymbolId, Sort)>, Sort, ExprId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Bool,
    Int,
    Real,
    // BitVec(u32),
    // Array(Sort, Sort),
}

/// Convert expression to SMT-LIB format
pub fn expr_to_smtlib(interner: &Interner, expr: ExprId) -> String {
    let e = interner.get(expr);
    match e {
        Expr::Var(sym) => chronos_core::symbol::symbol_str(*sym).to_string(),
        Expr::Int(n) => n.to_string(),
        Expr::Rat(r) => format!("(/ {} {})", r.numer(), r.denom()),
        Expr::Float(f) => f.to_string(),
        Expr::Add(args) => {
            let parts: Vec<String> = args.iter().map(|a| expr_to_smtlib(interner, *a)).collect();
            format!("(+ {})", parts.join(" "))
        }
        Expr::Mul(args) => {
            let parts: Vec<String> = args.iter().map(|a| expr_to_smtlib(interner, *a)).collect();
            format!("(* {})", parts.join(" "))
        }
        Expr::Pow(base, exp) => {
            format!("(^ {} {})", expr_to_smtlib(interner, *base), expr_to_smtlib(interner, *exp))
        }
        Expr::Fun(name, args) => {
            let fname = smtlib_function_name(*name);
            let args_str: Vec<String> = args.iter().map(|a| expr_to_smtlib(interner, *a)).collect();
            format!("({} {})", fname, args_str.join(" "))
        }
        Expr::Neg(e) => format!("(- {})", expr_to_smtlib(interner, *e)),
        Expr::Sub(a, b) => format!("(- {} {})", expr_to_smtlib(interner, *a), expr_to_smtlib(interner, *b)),
        Expr::Div(a, b) => format!("(/ {} {})", expr_to_smtlib(interner, *a), expr_to_smtlib(interner, *b)),
        _ => format!("; {}", chronos_core::to_ascii(interner, expr)),
    }
}

fn smtlib_function_name(sym: SymbolId) -> String {
    let s = chronos_core::symbol::symbol_str(sym);
    match s {
        "=" => "=".to_string(),
        "<" => "<".to_string(),
        "≤" | "<=" => "<=".to_string(),
        ">" => ">".to_string(),
        "≥" | ">=" => ">=".to_string(),
        "and" => "and".to_string(),
        "or" => "or".to_string(),
        "not" => "not".to_string(),
        "=>" => "=>".to_string(),
        "sin" => "sin".to_string(),
        "cos" => "cos".to_string(),
        "tan" => "tan".to_string(),
        "exp" => "exp".to_string(),
        "log" => "log".to_string(),
        "sqrt" => "sqrt".to_string(),
        _ => s.to_string(),
    }
}

/// Generate SMT-LIB script for a problem
pub fn generate_smtlib_script(
    interner: &Interner,
    constraints: &[SmtConstraint],
    logic: Option<&str>,
) -> String {
    let mut script = String::new();

    script.push_str("(set-logic ");
    script.push_str(logic.unwrap_or("QF_NRA"));
    script.push_str(")\n");

    for constraint in constraints {
        match constraint {
            SmtConstraint::Assert(e) => {
                script.push_str("(assert ");
                script.push_str(&expr_to_smtlib(interner, *e));
                script.push_str(")\n");
            }
            SmtConstraint::AssertNot(e) => {
                script.push_str("(assert (not ");
                script.push_str(&expr_to_smtlib(interner, *e));
                script.push_str("))\n");
            }
            SmtConstraint::DeclareConst(sym, sort) => {
                script.push_str(&format!("(declare-const {} {})\n",
                    chronos_core::symbol::symbol_str(*sym),
                    sort_to_smtlib(*sort)));
            }
            SmtConstraint::DeclareFun(sym, args, ret) => {
                let arg_sorts: Vec<String> = args.iter().map(|s| sort_to_smtlib(*s).to_string()).collect();
                script.push_str(&format!("(declare-fun {} ({}) {})\n",
                    chronos_core::symbol::symbol_str(*sym),
                    arg_sorts.join(" "),
                    sort_to_smtlib(*ret)));
            }
            SmtConstraint::DefineFun(sym, params, ret, body) => {
                let params_str: Vec<String> = params.iter()
                    .map(|(s, sort)| format!("{} {}", chronos_core::symbol::symbol_str(*s), sort_to_smtlib(*sort)))
                    .collect();
                script.push_str(&format!("(define-fun {} ({}) {} {})\n",
                    chronos_core::symbol::symbol_str(*sym),
                    params_str.join(" "),
                    sort_to_smtlib(*ret),
                    expr_to_smtlib(interner, *body)));
            }
        }
    }

    script.push_str("(check-sat)\n");
    script.push_str("(get-model)\n");

    script
}

fn sort_to_smtlib(sort: Sort) -> &'static str {
    match sort {
        Sort::Bool => "Bool",
        Sort::Int => "Int",
        Sort::Real => "Real",
    }
}

/// Mock SMT solver for testing/WASM
pub struct MockSmtSolver {
    pub constraints: Vec<SmtConstraint>,
}

impl MockSmtSolver {
    pub fn new() -> Self {
        Self { constraints: Vec::new() }
    }
}

impl SmtSolver for MockSmtSolver {
    fn name(&self) -> &'static str {
        "MockSmtSolver"
    }

    fn check_sat(&self, _constraints: &[SmtConstraint]) -> SmtResult {
        // Simplified: always SAT for testing
        SmtResult::Sat(Model { assignments: HashMap::new() })
    }

    fn get_model(&self) -> Option<Model> {
        Some(Model { assignments: HashMap::new() })
    }

    fn assert(&mut self, constraint: SmtConstraint) {
        self.constraints.push(constraint);
    }

    fn push(&mut self) {}
    fn pop(&mut self) {}
}

/// Z3 integration (conditional compilation)
#[cfg(feature = "z3")]
pub mod z3 {
    use super::*;
    use z3::{Config, Context, Solver, Ast, SatResult};

    pub struct Z3Solver {
        ctx: Context,
        solver: Solver,
    }

    impl Z3Solver {
        pub fn new() -> Self {
            let cfg = Config::new();
            let ctx = Context::new(&cfg);
            let solver = Solver::new(&ctx);
            Self { ctx, solver }
        }
    }

    impl SmtSolver for Z3Solver {
        fn name(&self) -> &'static str {
            "Z3"
        }

        fn check_sat(&self, constraints: &[SmtConstraint]) -> SmtResult {
            for c in constraints {
                if let SmtConstraint::Assert(e) = c {
                    // Would convert expression to Z3 AST
                    // self.solver.assert(&ast);
                }
            }
            match self.solver.check() {
                SatResult::Sat => SmtResult::Sat(Model { assignments: HashMap::new() }),
                SatResult::Unsat => SmtResult::Unsat,
                SatResult::Unknown => SmtResult::Unknown(self.solver.get_reason_unknown().to_string()),
            }
        }

        fn get_model(&self) -> Option<Model> {
            if self.solver.check() == SatResult::Sat {
                let model = self.solver.get_model().unwrap();
                // Convert Z3 model to our Model
                Some(Model { assignments: HashMap::new() })
            } else {
                None
            }
        }

        fn assert(&mut self, constraint: SmtConstraint) {
            if let SmtConstraint::Assert(e) = constraint {
                // self.solver.assert(&ast);
            }
        }

        fn push(&mut self) { self.solver.push(); }
        fn pop(&mut self) { self.solver.pop(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_smtlib_generation() {
        let mut interner = chronos_core::Interner::new();
        let x = chronos_core::symbol::intern("x");

        let var_x = interner.intern(chronos_core::Expr::Var(x));
        let zero = interner.intern(chronos_core::Expr::Int(num_bigint::BigInt::from(0)));
        let gt = interner.intern(chronos_core::Expr::Fun(
            chronos_core::symbol::intern(">"),
            smallvec::smallvec![var_x, zero],
        ));

        let constraints = vec![
            SmtConstraint::DeclareConst(x, Sort::Real),
            SmtConstraint::Assert(gt),
        ];

        let script = generate_smtlib_script(&interner, &constraints, Some("QF_NRA"));
        assert!(script.contains("(declare-const x Real)"));
        assert!(script.contains("(check-sat)"));
    }
}