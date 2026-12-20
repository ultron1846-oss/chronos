// Expression DAG with hash-consing for efficient symbolic computation
//
// This is the heart of Chronos's symbolic engine. Every expression is interned
// (hash-consed) so identical subexpressions share memory. This makes equality
// checks O(1) and enables efficient pattern matching.
//
// Joke: Why did the expression go to therapy? It had too many nested issues.

use crate::symbol::SymbolId;
use bumpalo::Bump;
use indexmap::IndexMap;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};
use smallvec::SmallVec;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use bincode::{Encode, Decode};
use serde::{Deserialize, Serialize};

/// Expression ID - compact reference to an interned expression
///
/// Just a u32 wrapper. Cheap to copy, cheap to store. The real data lives in the Interner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Encode, Decode)]
pub struct ExprId(pub u32);

impl ExprId {
    pub const fn new(id: u32) -> Self {
        ExprId(id)
    }

    pub fn as_u32(self) -> u32 {
        self.0
    }
}

impl fmt::Display for ExprId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ExprId({})", self.0)
    }
}

/// Core expression enum - hash-consed via the interner
///
/// Every variant is carefully designed for canonical representation:
/// - Add/Mul are n-ary and sorted (commutativity handled automatically)
/// - Sub/Div are sugar (a - b = a + (-b), a / b = a * b^-1)
/// - Deriv/Integral/Limit carry variable info for calculus
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Expr {
    /// Variable symbol (x, y, z, etc.)
    Var(SymbolId),
    /// Integer constant (arbitrary precision via BigInt)
    Int(BigInt),
    /// Rational constant (exact fraction via BigRational)
    Rat(BigRational),
    /// Floating-point constant (wrapped for total ordering)
    Float(OrderedFloat),
    /// Addition: n-ary, flattened, sorted
    Add(SmallVec<[ExprId; 4]>),
    /// Multiplication: n-ary, flattened, sorted
    Mul(SmallVec<[ExprId; 4]>),
    /// Power: base ^ exp
    Pow(ExprId, ExprId),
    /// Function application: f(args...)
    Fun(SymbolId, SmallVec<[ExprId; 4]>),
    /// Negation: -expr
    Neg(ExprId),
    /// Subtraction: a - b (sugar for a + (-b))
    Sub(ExprId, ExprId),
    /// Division: a / b (sugar for a * b^-1)
    Div(ExprId, ExprId),
    /// Derivative: d/dx expr
    Deriv(ExprId, SymbolId),
    /// Integral: ∫ expr dx from a to b
    Integral(ExprId, SymbolId, Option<ExprId>, Option<ExprId>),
    /// Limit: limit_{x→a} expr
    Limit(ExprId, SymbolId, ExprId, LimitDir),
    /// Matrix (for future linear algebra) - not yet implemented
    Matrix(Vec<Vec<ExprId>>),
    /// Piecewise: {(cond, expr), ...}
    Piecewise(SmallVec<[(ExprId, ExprId); 4]>),
}

/// Limit direction
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LimitDir {
    Plus,   // x → a⁺
    Minus,  // x → a⁻
    Both,   // x → a
}

/// Wrapper for f64 to provide total ordering (required for Hash/Eq)
#[derive(Debug, Clone, Copy, PartialOrd, Serialize, Deserialize)]
pub struct OrderedFloat(pub f64);

impl PartialEq for OrderedFloat {
    fn eq(&self, other: &Self) -> bool {
        // Compare bit representation to match Hash implementation
        // This distinguishes +0.0 and -0.0, satisfying Hash/Eq contract
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for OrderedFloat {}

impl Hash for OrderedFloat {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Hash the bit representation to distinguish +0.0 and -0.0
        self.0.to_bits().hash(state);
    }
}

impl OrderedFloat {
    pub fn new(val: f64) -> Self {
        OrderedFloat(val)
    }

    pub fn get(self) -> f64 {
        self.0
    }
}

impl fmt::Display for OrderedFloat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Expression interner with hash-consing for structural sharing
///
/// The interner is the backbone of the expression system. It deduplicates
/// expressions so that structurally identical expressions share the same ID.
/// This makes equality O(1) and enables efficient e-graph construction.
///
/// Joke: The interner has trust issues — it never stores the same thing twice.
#[derive(Debug)]
pub struct Interner {
    /// Bump arena for fast allocation (not actually used for Expr storage currently)
    arena: Bump,
    /// Hash map from expression to ID (for deduplication)
    map: HashMap<Expr, u32>,
    /// Reverse lookup: ID → expression (for traversal)
    reverse: Vec<Expr>,
}

impl Interner {
    /// Create a new interner
    pub fn new() -> Self {
        Self {
            arena: Bump::new(),
            map: HashMap::new(),
            reverse: vec![Expr::Int(BigInt::zero())], // Index 0 = dummy (reserved)
        }
    }

    /// Intern an expression, returning its ID (deduplicated)
    ///
    /// If the expression already exists, returns the existing ID.
    /// This is the hash-consing magic: identical expressions = identical IDs.
    pub fn intern(&mut self, expr: Expr) -> ExprId {
        if let Some(&id) = self.map.get(&expr) {
            return ExprId(id);
        }
        let id = self.reverse.len() as u32;
        self.map.insert(expr.clone(), id);
        self.reverse.push(expr);
        ExprId(id)
    }

    /// Get expression by ID
    pub fn get(&self, id: ExprId) -> &Expr {
        &self.reverse[id.0 as usize]
    }

    /// Get mutable expression by ID (for in-place modification during simplification)
    pub fn get_mut(&mut self, id: ExprId) -> &mut Expr {
        &mut self.reverse[id.0 as usize]
    }

    /// Number of interned expressions
    pub fn len(&self) -> usize {
        self.reverse.len() - 1 // Exclude dummy at index 0
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Reset the interner (for testing/benchmarks)
    pub fn reset(&mut self) {
        self.arena.reset();
        self.map.clear();
        self.reverse.clear();
        self.reverse.push(Expr::Int(BigInt::zero()));
    }
}

impl Default for Interner {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for Interner {
    fn clone(&self) -> Self {
        Self {
            arena: Bump::new(),
            map: self.map.clone(),
            reverse: self.reverse.clone(),
        }
    }
}

/// Expression builder for ergonomic construction
///
/// Provides convenient methods to build expressions with automatic
/// flattening and canonicalization (sorting for commutativity).
///
/// Joke: Builder pattern? More like "I'll build it myself" pattern.
pub struct ExprBuilder<'a> {
    interner: &'a mut Interner,
}

impl<'a> ExprBuilder<'a> {
    /// Get or create a SymbolId from a string (uses global symbol table)
    pub fn symbol(&mut self, name: &str) -> SymbolId {
        crate::symbol::intern(name)
    }

    /// Get a reference to the interner
    pub fn interner(&self) -> &Interner {
        self.interner
    }

    /// Get a mutable reference to the interner
    pub fn interner_mut(&mut self) -> &mut Interner {
        self.interner
    }
}

impl<'a> ExprBuilder<'a> {
    pub fn new(interner: &'a mut Interner) -> Self {
        Self { interner }
    }

    pub fn var(&mut self, sym: SymbolId) -> ExprId {
        self.interner.intern(Expr::Var(sym))
    }

    pub fn int(&mut self, n: i64) -> ExprId {
        self.interner.intern(Expr::Int(BigInt::from(n)))
    }

    pub fn bigint(&mut self, n: BigInt) -> ExprId {
        self.interner.intern(Expr::Int(n))
    }

    pub fn rat(&mut self, n: BigRational) -> ExprId {
        self.interner.intern(Expr::Rat(n))
    }

    pub fn float(&mut self, f: f64) -> ExprId {
        self.interner.intern(Expr::Float(OrderedFloat::new(f)))
    }

    pub fn add(&mut self, args: &[ExprId]) -> ExprId {
        // Flatten nested adds: (a + b) + c → a + b + c
        let mut flat = SmallVec::new();
        for &arg in args {
            if let Expr::Add(inner) = self.interner.get(arg) {
                flat.extend_from_slice(inner);
            } else {
                flat.push(arg);
            }
        }
        // Sort for canonical form (commutativity: a + b = b + a)
        flat.sort();
        self.interner.intern(Expr::Add(flat))
    }

    pub fn mul(&mut self, args: &[ExprId]) -> ExprId {
        // Flatten nested muls: (a * b) * c → a * b * c
        let mut flat = SmallVec::new();
        for &arg in args {
            if let Expr::Mul(inner) = self.interner.get(arg) {
                flat.extend_from_slice(inner);
            } else {
                flat.push(arg);
            }
        }
        // Sort for canonical form (commutativity: a * b = b * a)
        flat.sort();
        self.interner.intern(Expr::Mul(flat))
    }

    pub fn pow(&mut self, base: ExprId, exp: ExprId) -> ExprId {
        self.interner.intern(Expr::Pow(base, exp))
    }

    pub fn fun(&mut self, name: SymbolId, args: &[ExprId]) -> ExprId {
        let mut small = SmallVec::new();
        small.extend_from_slice(args);
        self.interner.intern(Expr::Fun(name, small))
    }

    pub fn neg(&mut self, expr: ExprId) -> ExprId {
        self.interner.intern(Expr::Neg(expr))
    }

    pub fn sub(&mut self, a: ExprId, b: ExprId) -> ExprId {
        self.interner.intern(Expr::Sub(a, b))
    }

    pub fn div(&mut self, a: ExprId, b: ExprId) -> ExprId {
        self.interner.intern(Expr::Div(a, b))
    }

    pub fn deriv(&mut self, expr: ExprId, var: SymbolId) -> ExprId {
        self.interner.intern(Expr::Deriv(expr, var))
    }

    pub fn integral(
        &mut self,
        expr: ExprId,
        var: SymbolId,
        lower: Option<ExprId>,
        upper: Option<ExprId>,
    ) -> ExprId {
        self.interner.intern(Expr::Integral(expr, var, lower, upper))
    }

    pub fn limit(
        &mut self,
        expr: ExprId,
        var: SymbolId,
        point: ExprId,
        dir: LimitDir,
    ) -> ExprId {
        self.interner.intern(Expr::Limit(expr, var, point, dir))
    }

    /// Intern an arbitrary expression directly
    pub fn intern(&mut self, expr: Expr) -> ExprId {
        self.interner.intern(expr)
    }
}

/// Expression visitor trait for traversing the DAG
pub trait ExprVisitor {
    fn visit(&mut self, id: ExprId, expr: &Expr);
    fn visit_children(&mut self, id: ExprId, expr: &Expr, interner: &Interner) {
        match expr {
            Expr::Add(args) | Expr::Mul(args) | Expr::Fun(_, args) => {
                for &arg in args {
                    self.visit(arg, interner.get(arg));
                }
            }
            Expr::Pow(base, exp) => {
                self.visit(*base, interner.get(*base));
                self.visit(*exp, interner.get(*exp));
            }
            Expr::Neg(e) | Expr::Deriv(e, _) => {
                self.visit(*e, interner.get(*e));
            }
            Expr::Sub(a, b) | Expr::Div(a, b) => {
                self.visit(*a, interner.get(*a));
                self.visit(*b, interner.get(*b));
            }
            Expr::Integral(e, _, Some(lo), Some(hi)) => {
                self.visit(*e, interner.get(*e));
                self.visit(*lo, interner.get(*lo));
                self.visit(*hi, interner.get(*hi));
            }
            Expr::Integral(e, _, Some(lo), None) => {
                self.visit(*e, interner.get(*e));
                self.visit(*lo, interner.get(*lo));
            }
            Expr::Integral(e, _, None, Some(hi)) => {
                self.visit(*e, interner.get(*e));
                self.visit(*hi, interner.get(*hi));
            }
            Expr::Integral(e, _, None, None) => {
                self.visit(*e, interner.get(*e));
            }
            Expr::Limit(e, _, lo, _) => {
                self.visit(*e, interner.get(*e));
                self.visit(*lo, interner.get(*lo));
            }
            Expr::Matrix(rows) => {
                for row in rows {
                    for &e in row {
                        self.visit(e, interner.get(e));
                    }
                }
            }
            Expr::Piecewise(pairs) => {
                for (cond, body) in pairs {
                    self.visit(*cond, interner.get(*cond));
                    self.visit(*body, interner.get(*body));
                }
            }
            Expr::Var(_) | Expr::Int(_) | Expr::Rat(_) | Expr::Float(_) => {}
        }
    }
}

/// Fold expressions bottom-up
pub fn fold_expr<F, R>(interner: &Interner, root: ExprId, mut f: F) -> R
where
    F: FnMut(ExprId, &Expr, &[R]) -> R,
{
    struct Folder<F, R> {
        f: F,
        results: Vec<R>,
    }

    impl<F, R> Folder<F, R>
    where
        F: FnMut(ExprId, &Expr, &[R]) -> R,
    {
        fn visit(&mut self, interner: &Interner, id: ExprId, expr: &Expr) {
            // Process children first (post-order)
            let start = self.results.len();
            self.visit_children_inner(interner, id, expr);
            let children = &self.results[start..];
            let result = (self.f)(id, expr, children);
            self.results.push(result);
        }

        fn visit_children_inner(&mut self, interner: &Interner, id: ExprId, expr: &Expr) {
            match expr {
                Expr::Add(args) | Expr::Mul(args) | Expr::Fun(_, args) => {
                    for &arg in args {
                        self.visit(interner, arg, interner.get(arg));
                    }
                }
                Expr::Pow(base, exp) => {
                    self.visit(interner, *base, interner.get(*base));
                    self.visit(interner, *exp, interner.get(*exp));
                }
                Expr::Neg(e) | Expr::Deriv(e, _) => {
                    self.visit(interner, *e, interner.get(*e));
                }
                Expr::Sub(a, b) | Expr::Div(a, b) => {
                    self.visit(interner, *a, interner.get(*a));
                    self.visit(interner, *b, interner.get(*b));
                }
                Expr::Integral(e, _, Some(lo), Some(hi)) => {
                    self.visit(interner, *e, interner.get(*e));
                    self.visit(interner, *lo, interner.get(*lo));
                    self.visit(interner, *hi, interner.get(*hi));
                }
                Expr::Integral(e, _, Some(lo), None) => {
                    self.visit(interner, *e, interner.get(*e));
                    self.visit(interner, *lo, interner.get(*lo));
                }
                Expr::Integral(e, _, None, Some(hi)) => {
                    self.visit(interner, *e, interner.get(*e));
                    self.visit(interner, *hi, interner.get(*hi));
                }
                Expr::Integral(e, _, None, None) => {
                    self.visit(interner, *e, interner.get(*e));
                }
                Expr::Limit(e, _, lo, _) => {
                    self.visit(interner, *e, interner.get(*e));
                    self.visit(interner, *lo, interner.get(*lo));
                }
                Expr::Matrix(rows) => {
                    for row in rows {
                        for &e in row {
                            self.visit(interner, e, interner.get(e));
                        }
                    }
                }
                Expr::Piecewise(pairs) => {
                    for (cond, body) in pairs {
                        self.visit(interner, *cond, interner.get(*cond));
                        self.visit(interner, *body, interner.get(*body));
                    }
                }
                Expr::Var(_) | Expr::Int(_) | Expr::Rat(_) | Expr::Float(_) => {}
            }
        }
    }

    let mut folder = Folder {
        f,
        results: Vec::new(),
    };
    let root_expr = interner.get(root);
    folder.visit(interner, root, root_expr);
    folder.results.pop().unwrap()
}

/// Map expressions bottom-up
pub fn map_expr<F>(interner: &mut Interner, root: ExprId, mut f: F) -> ExprId
where
    F: FnMut(ExprId, &Expr, &Interner) -> ExprId,
{
    struct Mapper<F> {
        f: F,
        mapping: IndexMap<ExprId, ExprId>,
    }

    impl<F> Mapper<F>
    where
        F: FnMut(ExprId, &Expr, &Interner) -> ExprId,
    {
        fn visit(&mut self, interner: &mut Interner, id: ExprId, expr: &Expr) {
            let start = self.mapping.len();
            self.visit_children_inner(interner, id, expr);
            let new_id = (self.f)(id, expr, interner);
            self.mapping.insert(id, new_id);
        }

        fn visit_children_inner(&mut self, interner: &mut Interner, _id: ExprId, expr: &Expr) {
            match expr {
                Expr::Add(args) | Expr::Mul(args) | Expr::Fun(_, args) => {
                    for &arg in args {
                        self.visit_expr(interner, arg);
                    }
                }
                Expr::Pow(base, exp) => {
                    self.visit_expr(interner, *base);
                    self.visit_expr(interner, *exp);
                }
                Expr::Neg(e) | Expr::Deriv(e, _) => {
                    self.visit_expr(interner, *e);
                }
                Expr::Sub(a, b) | Expr::Div(a, b) => {
                    self.visit_expr(interner, *a);
                    self.visit_expr(interner, *b);
                }
                Expr::Integral(e, _, Some(lo), Some(hi)) => {
                    self.visit_expr(interner, *e);
                    self.visit_expr(interner, *lo);
                    self.visit_expr(interner, *hi);
                }
                Expr::Integral(e, _, Some(lo), None) => {
                    self.visit_expr(interner, *e);
                    self.visit_expr(interner, *lo);
                }
                Expr::Integral(e, _, None, Some(hi)) => {
                    self.visit_expr(interner, *e);
                    self.visit_expr(interner, *hi);
                }
                Expr::Integral(e, _, None, None) => {
                    self.visit_expr(interner, *e);
                }
                Expr::Limit(e, _, lo, _) => {
                    self.visit_expr(interner, *e);
                    self.visit_expr(interner, *lo);
                }
                Expr::Matrix(rows) => {
                    for row in rows {
                        for &e in row {
                            self.visit_expr(interner, e);
                        }
                    }
                }
                Expr::Piecewise(pairs) => {
                    for (cond, body) in pairs {
                        self.visit_expr(interner, *cond);
                        self.visit_expr(interner, *body);
                    }
                }
                Expr::Var(_) | Expr::Int(_) | Expr::Rat(_) | Expr::Float(_) => {}
            }
        }

        fn visit_expr(&mut self, interner: &mut Interner, id: ExprId) {
            let expr = interner.get(id).clone();
            let start = self.mapping.len();
            self.visit_children_inner(interner, id, &expr);
            let new_id = (self.f)(id, &expr, interner);
            self.mapping.insert(id, new_id);
        }
    }

    let mut mapper = Mapper {
        f,
        mapping: IndexMap::new(),
    };
    mapper.visit_expr(interner, root);
    *mapper.mapping.get(&root).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbol::intern;

    #[test]
    fn test_hash_consing() {
        let mut interner = Interner::new();
        let x = intern("x");
        let one = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(1)
        };
        let var_x = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.var(x)
        };
        let e1 = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.add(&[one, var_x])
        };
        let e2 = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.add(&[one, var_x])
        };

        // Hash-consing should deduplicate
        assert_eq!(e1, e2);
    }

    #[test]
    fn test_flatten_add() {
        let mut interner = Interner::new();
        let x = intern("x");
        let one = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(1)
        };
        let var_x = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.var(x)
        };
        let a = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.add(&[one, var_x])
        };
        let two = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(2)
        };
        let b = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.add(&[a, two])
        };

        // Should be flattened to [1, 2, x]
        if let Expr::Add(args) = interner.get(b) {
            assert_eq!(args.len(), 3);
        } else {
            panic!("Expected Add");
        }
    }

    #[test]
    fn test_fold_expr() {
        let mut interner = Interner::new();
        let x = intern("x");
        let one = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(1)
        };
        let var_x = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.var(x)
        };
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.add(&[one, var_x])
        };

        // Count nodes
        let count = fold_expr(&interner, expr, |_, _, children| 1 + children.iter().sum::<usize>());
        assert_eq!(count, 3); // Add + Int + Var
    }
}