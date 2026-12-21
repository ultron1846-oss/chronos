// The egg `Language` used by the simplifier, plus conversions between
// Chronos `Expr` (in an `Interner`) and egg `RecExpr<MathLang>`.
//
// Chronos expressions use n-ary, flattened, sorted `Add`/`Mul`; the
// e-graph language is binary. Conversion folds n-ary nodes into a
// left-nested binary tree, and back-conversion re-flattens via
// `ExprBuilder` (which canonicalizes order), so round-trips are stable
// for the shapes the simplifier itself produces and consumes.

use crate::SimplifyError;
use chronos_core::symbol::symbol_str;
use chronos_core::expr::LimitDir;
use chronos_core::{Expr, ExprBuilder, ExprId, Interner};
use egg::{FromOp, Id, Language, RecExpr, Symbol};
use num_bigint::BigInt;
use num_rational::BigRational;
use std::fmt;

/// E-graph language for mathematical expressions.
///
/// Leaf payloads are canonical strings so that `op_name`-style pattern
/// matching works: `Int("0")` has operator `"0"`, `Var` carries the
/// variable name, `Fun` carries the function name (e.g. `"sin"`).
/// Binary operators store children in fixed arrays (egg requires
/// children to be a contiguous slice).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MathLang {
    /// Variable, e.g. `x`
    Var(Symbol),
    /// Integer constant in decimal, e.g. `"42"`, `"-1"`
    Int(String),
    /// Rational constant in canonical `"p/q"` form (reduced, q > 0)
    Rat(String),
    /// Floating-point constant (shortest round-trip decimal)
    Float(String),
    /// `a + b`
    Add([Id; 2]),
    /// `a - b`
    Sub([Id; 2]),
    /// `a * b`
    Mul([Id; 2]),
    /// `a / b`
    Div([Id; 2]),
    /// `a ^ b`
    Pow([Id; 2]),
    /// `-a`
    Neg([Id; 1]),
    /// `d(expr)/d(var)`; children `[expr, Var(var)]`
    Deriv([Id; 2]),
    /// Definite integral; children `[expr, Var(var), lower, upper]`
    /// with `NoBound` for a missing bound.
    Integral([Id; 4]),
    /// Limit; children `[expr, Var(var), point]`, direction payload
    /// is `"both"`, `"plus"` or `"minus"`.
    Limit([Id; 3], Symbol),
    /// Function application `name(args...)` (`sin`, `cos`, `exp`, ...)
    Fun(Symbol, Vec<Id>),
    /// Matrix entries flattened row-major plus the row lengths.
    Matrix(Vec<Id>, Vec<usize>),
    /// Piecewise `(cond, body)` pairs flattened.
    Piecewise(Vec<Id>),
    /// Sentinel for a missing integral bound.
    NoBound,
}

impl Language for MathLang {
    type Discriminant = std::mem::Discriminant<MathLang>;

    fn discriminant(&self) -> Self::Discriminant {
        std::mem::discriminant(self)
    }

    fn matches(&self, other: &Self) -> bool {
        use MathLang::*;
        if std::mem::discriminant(self) != std::mem::discriminant(other) {
            return false;
        }
        match (self, other) {
            (Var(a), Var(b)) => a == b,
            (Int(a), Int(b)) => a == b,
            (Rat(a), Rat(b)) => a == b,
            (Float(a), Float(b)) => a == b,
            (Fun(a, _), Fun(b, _)) => a == b,
            (Limit(_, a), Limit(_, b)) => a == b,
            (Matrix(_, a), Matrix(_, b)) => a == b,
            _ => true,
        }
    }

    fn children(&self) -> &[Id] {
        use MathLang::*;
        match self {
            Var(_) | Int(_) | Rat(_) | Float(_) | NoBound => &[],
            Add(ids) | Sub(ids) | Mul(ids) | Div(ids) | Pow(ids) | Deriv(ids) => ids,
            Neg(ids) => ids,
            Integral(ids) => ids,
            Limit(ids, _) => ids,
            Fun(_, ids) => ids,
            Matrix(ids, _) => ids,
            Piecewise(ids) => ids,
        }
    }

    fn children_mut(&mut self) -> &mut [Id] {
        use MathLang::*;
        match self {
            Var(_) | Int(_) | Rat(_) | Float(_) | NoBound => &mut [],
            Add(ids) | Sub(ids) | Mul(ids) | Div(ids) | Pow(ids) | Deriv(ids) => ids,
            Neg(ids) => ids,
            Integral(ids) => ids,
            Limit(ids, _) => ids,
            Fun(_, ids) => ids,
            Matrix(ids, _) => ids,
            Piecewise(ids) => ids,
        }
    }
}

impl fmt::Display for MathLang {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use MathLang::*;
        match self {
            Var(s) => write!(f, "{}", s),
            Int(s) | Rat(s) | Float(s) => write!(f, "{}", s),
            Add(_) => write!(f, "+"),
            Sub(_) | Neg(_) => write!(f, "-"),
            Mul(_) => write!(f, "*"),
            Div(_) => write!(f, "/"),
            Pow(_) => write!(f, "^"),
            Deriv(_) => write!(f, "deriv"),
            Integral(_) => write!(f, "integral"),
            Limit(_, _) => write!(f, "limit"),
            Fun(s, _) => write!(f, "{}", s),
            Matrix(_, _) => write!(f, "matrix"),
            Piecewise(_) => write!(f, "piecewise"),
            NoBound => write!(f, "~none"),
        }
    }
}

fn is_int_str(s: &str) -> bool {
    let t = s.strip_prefix('-').unwrap_or(s);
    !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())
}

fn is_rat_str(s: &str) -> bool {
    match s.split_once('/') {
        Some((a, b)) => is_int_str(a) && is_int_str(b),
        None => false,
    }
}

fn is_float_str(s: &str) -> bool {
    s.bytes().next().map(|b| b.is_ascii_digit() || b == b'-' || b == b'.').unwrap_or(false)
        && s.bytes().any(|b| b.is_ascii_digit())
        && (s.contains('.') || s.contains('e') || s.contains('E'))
        && s.parse::<f64>().is_ok()
}

impl FromOp for MathLang {
    type Error = String;

    fn from_op(op: &str, children: Vec<Id>) -> Result<Self, Self::Error> {
        use MathLang::*;
        let err = |what: &str| Err(format!("{}: bad arity {} for op {:?}", what, children.len(), op));
        match op {
            "+" if children.len() == 2 => Ok(Add([children[0], children[1]])),
            "-" if children.len() == 2 => Ok(Sub([children[0], children[1]])),
            "-" if children.len() == 1 => Ok(Neg([children[0]])),
            "*" if children.len() == 2 => Ok(Mul([children[0], children[1]])),
            "/" if children.len() == 2 => Ok(Div([children[0], children[1]])),
            "^" if children.len() == 2 => Ok(Pow([children[0], children[1]])),
            "deriv" if children.len() == 2 => Ok(Deriv([children[0], children[1]])),
            "integral" if children.len() == 4 => {
                Ok(Integral([children[0], children[1], children[2], children[3]]))
            }
            "limit" if children.len() == 3 => {
                Ok(Limit([children[0], children[1], children[2]], Symbol::from("both")))
            }
            "+" | "-" | "*" | "/" | "^" | "deriv" | "integral" | "limit" => {
                err("known operator")
            }
            _ if !children.is_empty() => Ok(Fun(Symbol::from(op), children)),
            _ if is_int_str(op) => Ok(Int(op.to_string())),
            _ if is_rat_str(op) => {
                // Canonicalize through BigRational when possible.
                match crate::analysis::parse_rat(op) {
                    Some(r) => Ok(crate::analysis::const_node(&r)),
                    None => Ok(Rat(op.to_string())),
                }
            }
            _ if is_float_str(op) => Ok(Float(op.to_string())),
            _ => Ok(Var(Symbol::from(op))),
        }
    }
}

/// Canonical `"p/q"` (or `"p"` for integers) string for a rational.
pub fn rat_string(r: &BigRational) -> String {
    if r.is_integer() {
        r.numer().to_string()
    } else {
        format!("{}/{}", r.numer(), r.denom())
    }
}

/// The `MathLang` leaf node representing a rational constant.
pub fn const_leaf(r: &BigRational) -> MathLang {
    if r.is_integer() {
        MathLang::Int(r.numer().to_string())
    } else {
        MathLang::Rat(rat_string(r))
    }
}

/// Convert a Chronos expression into an egg `RecExpr<MathLang>`.
pub fn expr_to_recexpr(interner: &Interner, expr: ExprId) -> RecExpr<MathLang> {
    fn build(interner: &Interner, expr: ExprId, out: &mut RecExpr<MathLang>) -> Id {
        use MathLang::*;
        match interner.get(expr) {
            Expr::Var(s) => out.add(Var(Symbol::from(symbol_str(*s)))),
            Expr::Int(n) => out.add(Int(n.to_string())),
            Expr::Rat(r) => out.add(const_leaf(r)),
            Expr::Float(f) => out.add(Float(f.0.to_string())),
            Expr::Add(args) => fold_nary(args, interner, out, 0, |a, b| Add([a, b])),
            Expr::Mul(args) => fold_nary(args, interner, out, 1, |a, b| Mul([a, b])),
            Expr::Pow(base, exp) => {
                let b = build(interner, *base, out);
                let e = build(interner, *exp, out);
                out.add(Pow([b, e]))
            }
            Expr::Sub(a, b) => {
                let a = build(interner, *a, out);
                let b = build(interner, *b, out);
                out.add(Sub([a, b]))
            }
            Expr::Div(a, b) => {
                let a = build(interner, *a, out);
                let b = build(interner, *b, out);
                out.add(Div([a, b]))
            }
            Expr::Neg(e) => {
                let e = build(interner, *e, out);
                out.add(Neg([e]))
            }
            Expr::Fun(name, args) => {
                let sym = Symbol::from(symbol_str(*name));
                let mut ids = Vec::with_capacity(args.len());
                for &a in args.iter() {
                    ids.push(build(interner, a, out));
                }
                out.add(Fun(sym, ids))
            }
            Expr::Deriv(e, v) => {
                let e = build(interner, *e, out);
                let v = out.add(Var(Symbol::from(symbol_str(*v))));
                out.add(Deriv([e, v]))
            }
            Expr::Integral(e, v, lo, hi) => {
                let e = build(interner, *e, out);
                let v = out.add(Var(Symbol::from(symbol_str(*v))));
                let lo = match lo {
                    Some(id) => build(interner, *id, out),
                    None => out.add(NoBound),
                };
                let hi = match hi {
                    Some(id) => build(interner, *id, out),
                    None => out.add(NoBound),
                };
                out.add(Integral([e, v, lo, hi]))
            }
            Expr::Limit(e, v, point, dir) => {
                let e = build(interner, *e, out);
                let v = out.add(Var(Symbol::from(symbol_str(*v))));
                let p = build(interner, *point, out);
                let d = match dir {
                    LimitDir::Plus => "plus",
                    LimitDir::Minus => "minus",
                    LimitDir::Both => "both",
                };
                out.add(Limit([e, v, p], Symbol::from(d)))
            }
            Expr::Matrix(rows) => {
                let mut ids = Vec::new();
                let mut lens = Vec::with_capacity(rows.len());
                for row in rows {
                    lens.push(row.len());
                    for &e in row {
                        ids.push(build(interner, e, out));
                    }
                }
                out.add(Matrix(ids, lens))
            }
            Expr::Piecewise(pairs) => {
                let mut ids = Vec::with_capacity(pairs.len() * 2);
                for (cond, body) in pairs.iter() {
                    ids.push(build(interner, *cond, out));
                    ids.push(build(interner, *body, out));
                }
                out.add(Piecewise(ids))
            }
        }
    }

    fn fold_nary<F>(
        args: &[ExprId],
        interner: &Interner,
        out: &mut RecExpr<MathLang>,
        identity: i64,
        op: F,
    ) -> Id
    where
        F: Fn(Id, Id) -> MathLang,
    {
        if args.is_empty() {
            return out.add(MathLang::Int(identity.to_string()));
        }
        let mut iter = args.iter();
        let mut acc = build(interner, *iter.next().unwrap(), out);
        for &a in iter {
            let b = build(interner, a, out);
            acc = out.add(op(acc, b));
        }
        acc
    }

    let mut rexpr = RecExpr::default();
    build(interner, expr, &mut rexpr);
    rexpr
}

fn var_name_of(rexpr: &RecExpr<MathLang>, id: Id) -> Option<String> {
    match &rexpr.as_ref()[usize::from(id)] {
        MathLang::Var(s) => Some(s.to_string()),
        _ => None,
    }
}

/// Convert an extracted `RecExpr<MathLang>` back into a Chronos `ExprId`,
/// interning into `interner` (which must correspond to the one the input
/// expression came from, so pre-existing subexpressions keep their IDs).
pub fn recexpr_to_expr(
    rexpr: &RecExpr<MathLang>,
    interner: &mut Interner,
) -> Result<ExprId, SimplifyError> {
    use MathLang::*;
    let nodes: &[MathLang] = rexpr.as_ref();
    let mut ids: Vec<ExprId> = Vec::with_capacity(nodes.len());
    let mut builder = ExprBuilder::new(interner);
    for node in nodes {
        let id = match node {
            Var(s) => builder.var(chronos_core::symbol::intern(s.as_str())),
            Int(s) => {
                let n: BigInt = s.parse().map_err(|_| {
                    SimplifyError::Extraction(format!("bad integer literal {:?}", s))
                })?;
                builder.bigint(n)
            }
            Rat(s) => {
                let r = crate::analysis::parse_rat(s).ok_or_else(|| {
                    SimplifyError::Extraction(format!("bad rational literal {:?}", s))
                })?;
                builder.rat(r)
            }
            Float(s) => {
                let v: f64 = s.parse().map_err(|_| {
                    SimplifyError::Extraction(format!("bad float literal {:?}", s))
                })?;
                builder.float(v)
            }
            Add([a, b]) => builder.add(&[ids[usize::from(*a)], ids[usize::from(*b)]]),
            Mul([a, b]) => builder.mul(&[ids[usize::from(*a)], ids[usize::from(*b)]]),
            Sub([a, b]) => builder.sub(ids[usize::from(*a)], ids[usize::from(*b)]),
            Div([a, b]) => builder.div(ids[usize::from(*a)], ids[usize::from(*b)]),
            Pow([a, b]) => builder.pow(ids[usize::from(*a)], ids[usize::from(*b)]),
            Neg([a]) => builder.neg(ids[usize::from(*a)]),
            Fun(name, args) => {
                let arg_ids: Vec<ExprId> =
                    args.iter().map(|a| ids[usize::from(*a)]).collect();
                builder.fun(chronos_core::symbol::intern(name.as_str()), &arg_ids)
            }
            Deriv([e, v]) => {
                let var = var_name_of(rexpr, *v).ok_or_else(|| {
                    SimplifyError::Extraction("deriv node without variable child".into())
                })?;
                builder.deriv(
                    ids[usize::from(*e)],
                    chronos_core::symbol::intern(&var),
                )
            }
            Integral([e, v, lo, hi]) => {
                let var = var_name_of(rexpr, *v).ok_or_else(|| {
                    SimplifyError::Extraction("integral node without variable child".into())
                })?;
                let bound = |b: &Id| -> Option<ExprId> {
                    match &nodes[usize::from(*b)] {
                        NoBound => None,
                        _ => Some(ids[usize::from(*b)]),
                    }
                };
                builder.integral(
                    ids[usize::from(*e)],
                    chronos_core::symbol::intern(&var),
                    bound(lo),
                    bound(hi),
                )
            }
            Limit([e, v, p], dir) => {
                let var = var_name_of(rexpr, *v).ok_or_else(|| {
                    SimplifyError::Extraction("limit node without variable child".into())
                })?;
                let d = match dir.as_str() {
                    "plus" => LimitDir::Plus,
                    "minus" => LimitDir::Minus,
                    _ => LimitDir::Both,
                };
                builder.limit(
                    ids[usize::from(*e)],
                    chronos_core::symbol::intern(&var),
                    ids[usize::from(*p)],
                    d,
                )
            }
            Matrix(flat, lens) => {
                let mut rows: Vec<Vec<ExprId>> = Vec::with_capacity(lens.len());
                let mut idx = 0usize;
                for &len in lens {
                    let mut row = Vec::with_capacity(len);
                    for _ in 0..len {
                        row.push(ids[usize::from(flat[idx])]);
                        idx += 1;
                    }
                    rows.push(row);
                }
                builder.intern(Expr::Matrix(rows))
            }
            Piecewise(flat) => {
                let mut pairs = smallvec::SmallVec::new();
                let mut it = flat.iter();
                while let (Some(c), Some(b)) = (it.next(), it.next()) {
                    pairs.push((ids[usize::from(*c)], ids[usize::from(*b)]));
                }
                builder.intern(Expr::Piecewise(pairs))
            }
            NoBound => builder.int(0),
        };
        ids.push(id);
    }
    ids.last().copied().ok_or_else(|| SimplifyError::Extraction("empty expression".into()))
}
