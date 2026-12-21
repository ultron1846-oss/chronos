// Constant-folding analysis for the e-graph.
//
// Every e-class carries:
//   * `value`: the exact rational value when the class is a known
//     numeric constant (all leaves `Int`/`Rat` and foldable ops),
//   * `has_var`: whether any expression in the class mentions a variable.
//
// `modify` materializes the folded constant as a leaf node in the
// class, so patterns like `(+ ?a 0)` see `2 + 3` as `5` directly.
// Condition helpers (`is_const`, `is_not_zero`, ...) are built on
// this data, replacing the old stub predicates that always returned
// `false` (which is why constant folding never fired before).

use crate::lang::MathLang;
use egg::{Analysis, DidMerge, EGraph, Id, Subst};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, ToPrimitive, Zero};
use std::str::FromStr;

/// Per-e-class analysis data.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConstData {
    /// Exact rational value, when the class is a numeric constant.
    pub value: Option<BigRational>,
    /// True when the expression mentions any variable.
    pub has_var: bool,
}

/// Parse an integer decimal string.
pub fn parse_int(s: &str) -> Option<BigInt> {
    BigInt::from_str(s).ok()
}

/// Parse a rational string: `"p"` or `"p/q"`.
pub fn parse_rat(s: &str) -> Option<BigRational> {
    if let Some((a, b)) = s.split_once('/') {
        let num = parse_int(a)?;
        let den = parse_int(b)?;
        if den.is_zero() {
            return None;
        }
        Some(BigRational::new(num, den))
    } else {
        parse_int(s).map(BigRational::from_integer)
    }
}

/// The `MathLang` leaf node for a rational constant.
pub fn const_node(v: &BigRational) -> MathLang {
    crate::lang::const_leaf(v)
}

fn lookup(egraph: &EGraph<MathLang, ConstantFoldAnalysis>, id: &Id) -> ConstData {
    egraph[*id].data.clone()
}

fn fold_binary(
    a: &ConstData,
    b: &ConstData,
    f: impl FnOnce(&BigRational, &BigRational) -> Option<BigRational>,
) -> ConstData {
    let value = match (&a.value, &b.value) {
        (Some(x), Some(y)) => f(x, y),
        _ => None,
    };
    ConstData {
        value,
        has_var: a.has_var || b.has_var,
    }
}

fn fold_pow(base: &BigRational, exp: &BigRational) -> Option<BigRational> {
    if !exp.is_integer() {
        return None;
    }
    let e = exp.to_integer().to_i64()?;
    let mag = e.unsigned_abs();
    if mag > 1024 {
        return None;
    }
    let mut acc = BigRational::one();
    let mut b = base.clone();
    let mut n = mag;
    while n > 0 {
        if n & 1 == 1 {
            acc *= &b;
        }
        n >>= 1;
        if n > 0 {
            b = &b * &b;
        }
    }
    if e < 0 {
        if acc.is_zero() {
            None
        } else {
            Some(BigRational::one() / acc)
        }
    } else {
        Some(acc)
    }
}

/// Egg analysis that tracks exact constant values per e-class and
/// folds them into materialized constant leaves.
#[derive(Debug, Default)]
pub struct ConstantFoldAnalysis;

impl Analysis<MathLang> for ConstantFoldAnalysis {
    type Data = ConstData;

    fn make(egraph: &mut EGraph<MathLang, Self>, enode: &MathLang, _id: Id) -> Self::Data {
        use MathLang::*;
        let any_var = |ids: &[Id]| ids.iter().any(|i| lookup(egraph, i).has_var);
        match enode {
            Var(_) => ConstData { value: None, has_var: true },
            Int(s) => ConstData {
                value: parse_int(s).map(BigRational::from_integer),
                has_var: false,
            },
            Rat(s) => ConstData { value: parse_rat(s), has_var: false },
            Float(_) | NoBound => ConstData { value: None, has_var: false },
            Add([a, b]) => {
                let (a, b) = (lookup(egraph, a), lookup(egraph, b));
                fold_binary(&a, &b, |x, y| Some(x + y))
            }
            Sub([a, b]) => {
                let (a, b) = (lookup(egraph, a), lookup(egraph, b));
                fold_binary(&a, &b, |x, y| Some(x - y))
            }
            Mul([a, b]) => {
                let (a, b) = (lookup(egraph, a), lookup(egraph, b));
                fold_binary(&a, &b, |x, y| Some(x * y))
            }
            Div([a, b]) => {
                let (a, b) = (lookup(egraph, a), lookup(egraph, b));
                fold_binary(&a, &b, |x, y| {
                    if y.is_zero() {
                        None
                    } else {
                        Some(x / y)
                    }
                })
            }
            Pow([a, b]) => {
                let (a, b) = (lookup(egraph, a), lookup(egraph, b));
                fold_binary(&a, &b, fold_pow)
            }
            Neg([a]) => {
                let a = lookup(egraph, a);
                ConstData {
                    value: a.value.as_ref().map(|v| -v.clone()),
                    has_var: a.has_var,
                }
            }
            Fun(_, args) => ConstData { value: None, has_var: any_var(args) },
            Deriv(ids) => ConstData { value: None, has_var: any_var(ids) },
            Integral(ids) => ConstData { value: None, has_var: any_var(ids) },
            Limit(ids, _) => ConstData { value: None, has_var: any_var(ids) },
            Matrix(ids, _) => ConstData { value: None, has_var: any_var(ids) },
            Piecewise(ids) => ConstData { value: None, has_var: any_var(ids) },
        }
    }

    fn merge(&mut self, to: &mut Self::Data, from: Self::Data) -> DidMerge {
        let before = to.clone();
        if to.value.is_none() {
            to.value = from.value.clone();
        }
        to.has_var = to.has_var && from.has_var;
        DidMerge(*to != before, from != *to)
    }

    fn modify(egraph: &mut EGraph<MathLang, Self>, id: Id) {
        let Some(v) = egraph[id].data.value.clone() else {
            return;
        };
        let node = const_node(&v);
        let canon = egraph.find(id);
        if egraph[canon].nodes.iter().any(|n| n == &node) {
            return;
        }
        let added = egraph.add(node);
        if egraph.find(added) != canon {
            egraph.union(id, added);
        }
    }
}

// ----- Condition helpers for conditional rewrites -----
//
// Each mirrors the idioms from egg's own math tutorial: pattern
// variable names are parsed to `egg::Var` and looked up in the subst.

type MathEgraph = EGraph<MathLang, ConstantFoldAnalysis>;

/// The bound e-class is a known numeric constant.
pub fn is_const(var: &str) -> impl Fn(&mut MathEgraph, Id, &Subst) -> bool {
    let var = var.parse().unwrap();
    move |egraph, _, subst| egraph[subst[var]].data.value.is_some()
}

/// The bound e-class is a known nonzero constant (unknown counts as nonzero).
pub fn is_not_zero(var: &str) -> impl Fn(&mut MathEgraph, Id, &Subst) -> bool {
    let var = var.parse().unwrap();
    move |egraph, _, subst| match &egraph[subst[var]].data.value {
        Some(v) => !v.is_zero(),
        None => true,
    }
}

/// The bound e-class is a known integer constant.
pub fn is_int(var: &str) -> impl Fn(&mut MathEgraph, Id, &Subst) -> bool {
    let var = var.parse().unwrap();
    move |egraph, _, subst| match &egraph[subst[var]].data.value {
        Some(v) => v.is_integer(),
        None => false,
    }
}

/// The bound e-class contains a `Var` node (it is/contains a variable leaf).
pub fn is_sym(var: &str) -> impl Fn(&mut MathEgraph, Id, &Subst) -> bool {
    let var = var.parse().unwrap();
    move |egraph, _, subst| {
        egraph[subst[var]]
            .nodes
            .iter()
            .any(|n| matches!(n, MathLang::Var(_)))
    }
}

/// The bound e-class does not depend on the variable bound to `w`:
/// either it is a known constant / variable-free, or it is a variable
/// distinct from `w`.
pub fn is_const_or_distinct_var(
    v: &str,
    w: &str,
) -> impl Fn(&mut MathEgraph, Id, &Subst) -> bool {
    let v = v.parse().unwrap();
    let w = w.parse().unwrap();
    move |egraph, _, subst| {
        let (vi, wi) = (subst[v], subst[w]);
        egraph.find(vi) != egraph.find(wi)
            && (egraph[vi].data.value.is_some()
                || !egraph[vi].data.has_var
                || egraph[vi]
                    .nodes
                    .iter()
                    .any(|n| matches!(n, MathLang::Var(_))))
    }
}

/// The bound e-class is a known constant different from -1
/// (for the integral power rule, which divides by n + 1).
pub fn is_const_not_neg_one(var: &str) -> impl Fn(&mut MathEgraph, Id, &Subst) -> bool {
    let var = var.parse().unwrap();
    move |egraph, _, subst| match &egraph[subst[var]].data.value {
        Some(v) => *v != BigRational::from_integer(BigInt::from(-1)),
        None => false,
    }
}
