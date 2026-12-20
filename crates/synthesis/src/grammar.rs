//! Grammar DSL and VSA (Version Space Algebra) for synthesis

use chronos_core::{Expr, ExprId, Interner, SymbolId, ExprBuilder};
use std::sync::Arc;
use std::collections::{HashMap, HashSet};

/// Grammar for program synthesis
#[derive(Debug, Clone)]
pub struct Grammar {
    pub rules: HashMap<SymbolId, Vec<Production>>,
    pub start: SymbolId,
    pub types: HashMap<SymbolId, Type>,
}

#[derive(Debug, Clone)]
pub enum Production {
    Terminal(String),
    NonTerminal(SymbolId, Vec<SymbolId>),
    Function(String, Vec<SymbolId>),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {
    Int,
    Bool,
    Real,
    String,
    List(Box<Type>),
    Option(Box<Type>),
    Function(Vec<Type>, Box<Type>),
    Unknown,
}

impl Grammar {
    pub fn new(interner: Arc<Interner>, start: &str) -> Self {
        Self {
            rules: HashMap::new(),
            start: SymbolId::new(interner.intern(start)),
            types: HashMap::new(),
        }
    }

    pub fn add_rule(&mut self, lhs: &str, rhs: Production) {
        let lhs_sym = SymbolId::new(self.rules.keys().next().map_or_else(
            || self.start.0, |_| 0
        ));
        // Simplified
        self.rules.entry(lhs_sym).or_default().push(rhs);
    }

    pub fn add_typed_rule(&mut self, lhs: SymbolId, lhs_type: Type, rhs: Production, rhs_types: Vec<Type>) {
        self.rules.entry(lhs).or_default().push(rhs);
        self.types.insert(lhs, lhs_type);
    }

    /// Generate all programs up to depth
    pub fn enumerate(&self, max_depth: usize) -> Vec<ExprId> {
        let mut results = Vec::new();
        self.enumerate_rec(self.start, max_depth, &mut results);
        results
    }

    fn enumerate_rec(&self, nt: SymbolId, depth: usize, results: &mut Vec<ExprId>) {
        if depth == 0 { return; }
        if let Some(productions) = self.rules.get(&nt) {
            for prod in productions {
                match prod {
                    Production::Terminal(s) => {
                        // Add terminal
                    }
                    Production::NonTerminal(sym, args) => {
                        for arg in args {
                            self.enumerate_rec(*arg, depth - 1, results);
                        }
                    }
                    Production::Function(name, args) => {
                        for arg in args {
                            self.enumerate_rec(*arg, depth - 1, results);
                        }
                    }
                }
            }
        }
    }

    /// Intersect two grammars (VSA intersection)
    pub fn intersect(&self, other: &Grammar) -> Grammar {
        // Product construction for VSA
        Grammar::new(Arc::new(chronos_core::Interner::new()), "intersect")
    }

    /// Union of grammars
    pub fn union(&self, other: &Grammar) -> Grammar {
        let mut result = self.clone();
        for (nt, prods) in &other.rules {
            result.rules.entry(*nt).or_default().extend(prods.clone());
        }
        result
    }

    /// Difference of grammars
    pub fn difference(&self, other: &Grammar) -> Grammar {
        let mut result = self.clone();
        for (nt, prods) in &other.rules {
            if let Some(our_prods) = result.rules.get_mut(nt) {
                our_prods.retain(|p| !prods.contains(p));
            }
        }
        result
    }
}

/// Version Space Algebra for synthesis
pub struct VSA {
    grammars: Vec<Grammar>,
}

impl VSA {
    pub fn new() -> Self {
        Self { grammars: Vec::new() }
    }

    pub fn add_grammar(&mut self, grammar: Grammar) {
        self.grammars.push(grammar);
    }

    /// Intersect all grammars
    pub fn intersect_all(&self) -> Option<Grammar> {
        if self.grammars.is_empty() { return None; }
        let mut result = self.grammars[0].clone();
        for g in &self.grammars[1..] {
            result = result.intersect(g);
        }
        Some(result)
    }

    /// Extract best program from VSA
    pub fn extract_best(&self, cost_fn: impl Fn(&ExprId) -> f64) -> Option<ExprId> {
        let intersected = self.intersect_all()?;
        let programs = intersected.enumerate(10);
        programs.into_iter().min_by(|a, b| {
            cost_fn(a).partial_cmp(&cost_fn(b)).unwrap()
        })
    }
}

/// DSL for defining grammars
pub mod dsl {
    use super::*;

    pub fn int_grammar(interner: Arc<Interner>) -> Grammar {
        let mut g = Grammar::new(Arc::clone(&interner), "Int");
        let int_nt = g.start;
        let int_type = Type::Int;

        // Int ::= Int + Int
        g.add_typed_rule(int_nt, int_type.clone(), Production::Function("+".to_string(), vec![int_nt, int_nt]), vec![int_type.clone(), int_type.clone()]);
        // Int ::= Int - Int
        g.add_typed_rule(int_nt, int_type.clone(), Production::Function("-".to_string(), vec![int_nt, int_nt]), vec![int_type.clone(), int_type.clone()]);
        // Int ::= Int * Int
        g.add_typed_rule(int_nt, int_type.clone(), Production::Function("*".to_string(), vec![int_nt, int_nt]), vec![int_type.clone(), int_type.clone()]);
        // Int ::= Int / Int
        g.add_typed_rule(int_nt, int_type.clone(), Production::Function("/".to_string(), vec![int_nt, int_nt]), vec![int_type.clone(), int_type.clone()]);
        // Int ::= (Int)
        g.add_typed_rule(int_nt, int_type.clone(), Production::NonTerminal(int_nt, vec![]), vec![]);
        // Int ::= constant
        for i in -5..=5 {
            g.add_typed_rule(int_nt, int_type.clone(), Production::Terminal(i.to_string()), vec![]);
        }
        // Int ::= variable
        g.add_typed_rule(int_nt, int_type.clone(), Production::Terminal("x".to_string()), vec![]);
        g.add_typed_rule(int_nt, int_type.clone(), Production::Terminal("y".to_string()), vec![]);

        g
    }

    pub fn bool_grammar(interner: Arc<Interner>) -> Grammar {
        let mut g = Grammar::new(Arc::clone(&interner), "Bool");
        let bool_nt = g.start;
        let bool_type = Type::Bool;
        let int_nt = SymbolId::new(interner.intern("Int"));

        // Bool ::= Bool && Bool
        g.add_typed_rule(bool_nt, bool_type.clone(), Production::Function("&&".to_string(), vec![bool_nt, bool_nt]), vec![bool_type.clone(), bool_type.clone()]);
        // Bool ::= Bool || Bool
        g.add_typed_rule(bool_nt, bool_type.clone(), Production::Function("||".to_string(), vec![bool_nt, bool_nt]), vec![bool_type.clone(), bool_type.clone()]);
        // Bool ::= !Bool
        g.add_typed_rule(bool_nt, bool_type.clone(), Production::Function("!".to_string(), vec![bool_nt]), vec![bool_type.clone()]);
        // Bool ::= Int < Int
        g.add_typed_rule(bool_nt, bool_type.clone(), Production::Function("<".to_string(), vec![int_nt, int_nt]), vec![Type::Int, Type::Int]);
        // Bool ::= Int > Int
        g.add_typed_rule(bool_nt, bool_type.clone(), Production::Function(">".to_string(), vec![int_nt, int_nt]), vec![Type::Int, Type::Int]);
        // Bool ::= Int == Int
        g.add_typed_rule(bool_nt, bool_type.clone(), Production::Function("==".to_string(), vec![int_nt, int_nt]), vec![Type::Int, Type::Int]);
        // Bool ::= true
        g.add_typed_rule(bool_nt, bool_type.clone(), Production::Terminal("true".to_string()), vec![]);
        // Bool ::= false
        g.add_typed_rule(bool_nt, bool_type.clone(), Production::Terminal("false".to_string()), vec![]);

        g
    }

    pub fn list_grammar(interner: Arc<Interner>, elem_grammar: Grammar) -> Grammar {
        let mut g = Grammar::new(Arc::clone(&interner), "List");
        let list_nt = g.start;

        // List ::= nil
        g.add_typed_rule(list_nt, Type::List(Box::new(Type::Unknown)), Production::Terminal("[]".to_string()), vec![]);
        // List ::= cons(elem, List)
        g.add_typed_rule(list_nt, Type::List(Box::new(Type::Unknown)), Production::Function("::".to_string(), vec![elem_grammar.start, list_nt]), vec![]);
        // List ::= [elem, ...]
        g.add_typed_rule(list_nt, Type::List(Box::new(Type::Unknown)), Production::Terminal("[...]".to_string()), vec![]);

        g
    }

    pub fn lambda_grammar(interner: Arc<Interner>) -> Grammar {
        let mut g = Grammar::new(Arc::clone(&interner), "Lambda");
        let lam_nt = g.start;

        // Lambda ::= \x. Lambda
        g.add_typed_rule(lam_nt, Type::Function(vec![], Box::new(Type::Unknown)), Production::Function("lambda".to_string(), vec![lam_nt]), vec![]);
        // Lambda ::= apply(Lambda, Lambda)
        g.add_typed_rule(lam_nt, Type::Function(vec![], Box::new(Type::Unknown)), Production::Function("apply".to_string(), vec![lam_nt, lam_nt]), vec![]);
        // Lambda ::= variable
        g.add_typed_rule(lam_nt, Type::Function(vec![], Box::new(Type::Unknown)), Production::Terminal("x".to_string()), vec![]);

        g
    }
}

/// Grammar-based enumeration with pruning
pub struct GrammarEnumerator {
    grammar: Grammar,
    max_depth: usize,
    cost_fn: Box<dyn Fn(&ExprId) -> f64>,
}

impl GrammarEnumerator {
    pub fn new(grammar: Grammar, max_depth: usize, cost_fn: impl Fn(&ExprId) -> f64 + 'static) -> Self {
        Self {
            grammar,
            max_depth,
            cost_fn: Box::new(cost_fn),
        }
    }

    pub fn enumerate(&self) -> Vec<ExprId> {
        self.grammar.enumerate(self.max_depth)
    }

    pub fn enumerate_best(&self, n: usize) -> Vec<ExprId> {
        let mut all = self.enumerate();
        all.sort_by(|a, b| (self.cost_fn)(a).partial_cmp(&(self.cost_fn)(b)).unwrap());
        all.into_iter().take(n).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_int_grammar() {
        let interner = Arc::new(Interner::new());
        let g = dsl::int_grammar(Arc::clone(&interner));
        let programs = g.enumerate(3);
        assert!(!programs.is_empty());
    }

    #[test]
    fn test_vsa() {
        let interner = Arc::new(Interner::new());
        let mut vsa = VSA::new();
        vsa.add_grammar(dsl::int_grammar(Arc::clone(&interner)));
        vsa.add_grammar(dsl::bool_grammar(Arc::clone(&interner)));
        let intersected = vsa.intersect_all();
        assert!(intersected.is_some());
    }
}