// Serialization: bincode, JSON export/import

use crate::expr::{Expr, ExprId, OrderedFloat};
use crate::symbol::SymbolId;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};
use serde::{Deserialize, Serialize};
use smallvec::SmallVec;
use std::collections::HashMap;
use bincode::config::standard as bincode_standard;

/// Serializable expression (without interner references)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum SExpr {
    Var(String), // Symbol name
    Int(String), // BigInt as decimal string
    Rat(String, String), // (numer, denom) as decimal strings
    Float(f64),
    Add(Vec<u32>), // Indices into expression list
    Mul(Vec<u32>),
    Pow(u32, u32),
    Fun(String, Vec<u32>), // Function name, arg indices
    Neg(u32),
    Sub(u32, u32),
    Div(u32, u32),
    Deriv(u32, String), // expr index, variable name
    Integral(u32, String, Option<u32>, Option<u32>), // expr, var, lower, upper
    Limit(u32, String, u32, LimitDir), // expr, var, point, dir
    Matrix(Vec<Vec<u32>>),
    Piecewise(Vec<(u32, u32)>), // (cond, body) pairs
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub enum LimitDir {
    Plus,
    Minus,
    Both,
}

/// Serialized expression bundle
#[derive(Debug, Clone, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub struct ExprBundle {
    pub expressions: Vec<SExpr>,
    pub root: u32,
}

impl ExprBundle {
    pub fn new(expressions: Vec<SExpr>, root: u32) -> Self {
        Self { expressions, root }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap()
    }

    pub fn to_json_pretty(&self) -> String {
        serde_json::to_string_pretty(self).unwrap()
    }

    pub fn to_bincode(&self) -> Vec<u8> {
        bincode::encode_to_vec(self, bincode_standard()).unwrap()
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    pub fn from_bincode(bytes: &[u8]) -> Result<Self, bincode::error::DecodeError> {
        bincode::decode_from_slice(bytes, bincode_standard()).map(|(v, _)| v)
    }
}

/// Serialize an expression DAG to a bundle
pub fn serialize_expr(interner: &crate::expr::Interner, root: ExprId) -> ExprBundle {
    use crate::expr::ExprVisitor;
    use indexmap::IndexMap;

    struct Serializer<'a> {
        interner: &'a crate::expr::Interner,
        expr_map: IndexMap<ExprId, u32>,
        exprs: Vec<SExpr>,
        symbol_names: HashMap<SymbolId, String>,
    }

    impl<'a> Serializer<'a> {
        fn new(interner: &'a crate::expr::Interner) -> Self {
            Self {
                interner,
                expr_map: IndexMap::new(),
                exprs: Vec::new(),
                symbol_names: HashMap::new(),
            }
        }

        fn get_symbol_name(&mut self, sym: SymbolId) -> String {
            if let Some(name) = self.symbol_names.get(&sym) {
                return name.clone();
            }
            let name = crate::symbol::symbol_str(sym).to_string();
            self.symbol_names.insert(sym, name.clone());
            name
        }

        fn intern_sexpr(&mut self, sexpr: SExpr) -> u32 {
            let idx = self.exprs.len() as u32;
            self.exprs.push(sexpr);
            idx
        }

        fn serialize(&mut self, id: ExprId) -> u32 {
            if let Some(&idx) = self.expr_map.get(&id) {
                return idx;
            }

            let expr = self.interner.get(id).clone();
            let sexpr = match expr {
                Expr::Var(sym) => SExpr::Var(self.get_symbol_name(sym)),
                Expr::Int(n) => SExpr::Int(n.to_string()),
                Expr::Rat(r) => SExpr::Rat(r.numer().to_string(), r.denom().to_string()),
                Expr::Float(f) => SExpr::Float(f.0),
                Expr::Add(args) => {
                    let idxs: Vec<u32> = args.iter().map(|a| self.serialize(*a)).collect();
                    SExpr::Add(idxs)
                }
                Expr::Mul(args) => {
                    let idxs: Vec<u32> = args.iter().map(|a| self.serialize(*a)).collect();
                    SExpr::Mul(idxs)
                }
                Expr::Pow(base, exp) => {
                    let b = self.serialize(base);
                    let e = self.serialize(exp);
                    SExpr::Pow(b, e)
                }
                Expr::Fun(name, args) => {
                    let idxs: Vec<u32> = args.iter().map(|a| self.serialize(*a)).collect();
                    SExpr::Fun(self.get_symbol_name(name), idxs)
                }
                Expr::Neg(e) => SExpr::Neg(self.serialize(e)),
                Expr::Sub(a, b) => SExpr::Sub(self.serialize(a), self.serialize(b)),
                Expr::Div(a, b) => SExpr::Div(self.serialize(a), self.serialize(b)),
                Expr::Deriv(e, var) => {
                    SExpr::Deriv(self.serialize(e), self.get_symbol_name(var))
                }
                Expr::Integral(e, var, lo, hi) => SExpr::Integral(
                    self.serialize(e),
                    self.get_symbol_name(var),
                    lo.map(|l| self.serialize(l)),
                    hi.map(|h| self.serialize(h)),
                ),
                Expr::Limit(e, var, point, dir) => SExpr::Limit(
                    self.serialize(e),
                    self.get_symbol_name(var),
                    self.serialize(point),
                    match dir {
                        crate::expr::LimitDir::Plus => LimitDir::Plus,
                        crate::expr::LimitDir::Minus => LimitDir::Minus,
                        crate::expr::LimitDir::Both => LimitDir::Both,
                    },
                ),
                Expr::Matrix(rows) => SExpr::Matrix(
                    rows.iter()
                        .map(|row| row.iter().map(|e| self.serialize(*e)).collect())
                        .collect(),
                ),
                Expr::Piecewise(pairs) => SExpr::Piecewise(
                    pairs
                        .iter()
                        .map(|(c, b)| (self.serialize(*c), self.serialize(*b)))
                        .collect(),
                ),
            };

            let idx = self.intern_sexpr(sexpr);
            self.expr_map.insert(id, idx);
            idx
        }
    }

    let mut serializer = Serializer::new(interner);
    let root_idx = serializer.serialize(root);
    ExprBundle::new(serializer.exprs, root_idx)
}

/// Deserialize a bundle back into an interner
pub fn deserialize_expr(bundle: &ExprBundle) -> (crate::expr::Interner, ExprId) {
    use crate::expr::{Expr, ExprBuilder, ExprId, Interner};
    use crate::symbol::intern;

    let mut interner = Interner::new();
    let mut id_map: Vec<ExprId> = vec![ExprId::new(0); bundle.expressions.len()];

    for (idx, sexpr) in bundle.expressions.iter().enumerate() {
        let eid = match sexpr {
            SExpr::Var(name) => {
                let sym = intern(name);
                ExprBuilder::new(&mut interner).var(sym)
            }
            SExpr::Int(s) => {
                let n = s.parse::<BigInt>().unwrap();
                ExprBuilder::new(&mut interner).bigint(n)
            }
            SExpr::Rat(num, den) => {
                let n = num.parse::<BigInt>().unwrap();
                let d = den.parse::<BigInt>().unwrap();
                ExprBuilder::new(&mut interner).rat(BigRational::new(n, d))
            }
            SExpr::Float(f) => ExprBuilder::new(&mut interner).float(*f),
            SExpr::Add(args) => {
                let eids: Vec<ExprId> = args.iter().map(|&i| id_map[i as usize]).collect();
                ExprBuilder::new(&mut interner).add(&eids)
            }
            SExpr::Mul(args) => {
                let eids: Vec<ExprId> = args.iter().map(|&i| id_map[i as usize]).collect();
                ExprBuilder::new(&mut interner).mul(&eids)
            }
            SExpr::Pow(base, exp) => {
                ExprBuilder::new(&mut interner).pow(id_map[*base as usize], id_map[*exp as usize])
            }
            SExpr::Fun(name, args) => {
                let sym = intern(name);
                let eids: Vec<ExprId> = args.iter().map(|&i| id_map[i as usize]).collect();
                ExprBuilder::new(&mut interner).fun(sym, &eids)
            }
            SExpr::Neg(e) => ExprBuilder::new(&mut interner).neg(id_map[*e as usize]),
            SExpr::Sub(a, b) => ExprBuilder::new(&mut interner).sub(id_map[*a as usize], id_map[*b as usize]),
            SExpr::Div(a, b) => ExprBuilder::new(&mut interner).div(id_map[*a as usize], id_map[*b as usize]),
            SExpr::Deriv(e, var) => {
                let sym = intern(var);
                ExprBuilder::new(&mut interner).deriv(id_map[*e as usize], sym)
            }
            SExpr::Integral(e, var, lo, hi) => {
                let sym = intern(var);
                ExprBuilder::new(&mut interner).integral(
                    id_map[*e as usize],
                    sym,
                    lo.map(|l| id_map[l as usize]),
                    hi.map(|h| id_map[h as usize]),
                )
            }
            SExpr::Limit(e, var, point, dir) => {
                let sym = intern(var);
                let limit_dir = match dir {
                    LimitDir::Plus => crate::expr::LimitDir::Plus,
                    LimitDir::Minus => crate::expr::LimitDir::Minus,
                    LimitDir::Both => crate::expr::LimitDir::Both,
                };
                ExprBuilder::new(&mut interner).limit(
                    id_map[*e as usize],
                    sym,
                    id_map[*point as usize],
                    limit_dir,
                )
            }
            SExpr::Matrix(rows) => {
                let matrix: Vec<Vec<ExprId>> = rows
                    .iter()
                    .map(|row| row.iter().map(|&i| id_map[i as usize]).collect())
                    .collect();
                interner.intern(Expr::Matrix(matrix))
            }
            SExpr::Piecewise(pairs) => {
                let pairs: Vec<(ExprId, ExprId)> = pairs
                    .iter()
                    .map(|(c, b)| (id_map[*c as usize], id_map[*b as usize]))
                    .collect();
                interner.intern(Expr::Piecewise(pairs.into()))
            }
        };
        id_map[idx] = eid;
    }

    (interner, id_map[bundle.root as usize])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::{ExprBuilder, Interner};
    use crate::pretty::to_ascii;
    use crate::symbol::intern;

    #[test]
    fn test_serialize_deserialize() {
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

        let bundle = serialize_expr(&interner, expr);
        let (new_interner, new_root) = deserialize_expr(&bundle);

        assert_eq!(to_ascii(&interner, expr), to_ascii(&new_interner, new_root));
    }

    #[test]
    fn test_json_roundtrip() {
        let mut interner = Interner::new();
        let x = intern("x");
        let two = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(2)
        };
        let var_x = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.var(x)
        };
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.mul(&[two, var_x])
        };

        let bundle = serialize_expr(&interner, expr);
        let json = bundle.to_json();
        let bundle2 = ExprBundle::from_json(&json).unwrap();
        let (new_interner, new_root) = deserialize_expr(&bundle2);

        assert_eq!(to_ascii(&interner, expr), to_ascii(&new_interner, new_root));
    }

    #[test]
    fn test_bincode_roundtrip() {
        let mut interner = Interner::new();
        let x = intern("x");
        let var_x = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.var(x)
        };
        let three = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(3)
        };
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.pow(var_x, three)
        };

        let bundle = serialize_expr(&interner, expr);
        let bytes = bundle.to_bincode();
        let bundle2 = ExprBundle::from_bincode(&bytes).unwrap();
        let (new_interner, new_root) = deserialize_expr(&bundle2);

        assert_eq!(to_ascii(&interner, expr), to_ascii(&new_interner, new_root));
    }
}