// Expression extraction from e-graph

use egg::{CostFunction, EGraph, Extractor, Id, Language, RecExpr};
use chronos_core::{Expr, ExprBuilder, ExprId, Interner};
use std::collections::HashMap;

/// Size-based cost function for extraction
#[derive(Debug, Clone, Default)]
pub struct SizeExtractor;

impl<L: Language> CostFunction<L> for SizeExtractor {
    type Cost = usize;

    fn cost<C>(&mut self, enode: &L, mut costs: C) -> Self::Cost
    where
        C: FnMut(Id) -> Self::Cost,
    {
        // Base cost of 1 for the node itself, plus sum of children
        1 + enode.iter().map(costs).sum::<usize>()
    }
}

/// Complexity-based cost function
#[derive(Debug, Clone, Default)]
pub struct ComplexityExtractor;

impl<L: Language> CostFunction<L> for ComplexityExtractor {
    type Cost = usize;

    fn cost<C>(&mut self, enode: &L, mut costs: C) -> Self::Cost
    where
        C: FnMut(Id) -> Self::Cost,
    {
        // Weight different operations differently
        let base_cost = match enode.op_name() {
            "Var" | "Int" | "Rat" | "Float" => 1,
            "Add" | "Mul" => 2,
            "Pow" => 3,
            "Fun" => 4,
            "Neg" | "Sub" | "Div" => 2,
            "Deriv" | "Integral" | "Limit" => 5,
            _ => 3,
        };
        base_cost + enode.iter().map(costs).sum::<usize>()
    }
}

/// Extract an expression from an e-graph RecExpr
pub fn extract_expr(
    egraph: &EGraph<Expr, ()>,
    rec_expr: &RecExpr<Expr>,
    builder: &mut ExprBuilder,
) -> Result<ExprId, String> {
    let mut id_map: HashMap<Id, ExprId> = HashMap::new();

    for (id, node) in rec_expr.as_ref().iter().enumerate() {
        let eid = match node {
            Expr::Var(sym) => builder.var(*sym),
            Expr::Int(n) => builder.bigint(n.clone()),
            Expr::Rat(r) => builder.rat(r.clone()),
            Expr::Float(f) => builder.float(f.0),
            Expr::Add(args) => {
                let eids: Vec<ExprId> = args.iter().map(|id| id_map[id]).collect();
                builder.add(&eids)
            }
            Expr::Mul(args) => {
                let eids: Vec<ExprId> = args.iter().map(|id| id_map[id]).collect();
                builder.mul(&eids)
            }
            Expr::Pow(base, exp) => builder.pow(id_map[base], id_map[exp]),
            Expr::Fun(name, args) => {
                let eids: Vec<ExprId> = args.iter().map(|id| id_map[id]).collect();
                builder.fun(*name, &eids)
            }
            Expr::Neg(e) => builder.neg(id_map[e]),
            Expr::Sub(a, b) => builder.sub(id_map[a], id_map[b]),
            Expr::Div(a, b) => builder.div(id_map[a], id_map[b]),
            Expr::Deriv(e, var) => builder.deriv(id_map[e], *var),
            Expr::Integral(e, var, lo, hi) => {
                builder.integral(id_map[e], *var, lo.map(|l| id_map[l]), hi.map(|h| id_map[h]))
            }
            Expr::Limit(e, var, point, dir) => {
                builder.limit(id_map[e], *var, id_map[point], *dir)
            }
            Expr::Matrix(rows) => {
                let matrix: Vec<Vec<ExprId>> = rows
                    .iter()
                    .map(|row| row.iter().map(|id| id_map[id]).collect())
                    .collect();
                builder.interner.intern(Expr::Matrix(matrix))
            }
            Expr::Piecewise(pairs) => {
                let pairs: Vec<(ExprId, ExprId)> = pairs
                    .iter()
                    .map(|(c, b)| (id_map[c], id_map[b]))
                    .collect();
                builder.interner.intern(Expr::Piecewise(pairs.into()))
            }
        };
        id_map.insert(Id::from(id), eid);
    }

    // The last inserted is the root
    Ok(id_map[&Id::from(rec_expr.as_ref().len() - 1)])
}

/// Extract multiple expressions from an e-graph
pub fn extract_multi(
    egraph: &EGraph<Expr, ()>,
    roots: &[Id],
    builder: &mut ExprBuilder,
) -> Result<Vec<ExprId>, String> {
    let mut results = Vec::new();
    for &root in roots {
        let extractor = Extractor::new(egraph, SizeExtractor);
        let (_, best) = extractor.find_best(root).map_err(|e| e.to_string())?;
        results.push(extract_expr(egraph, &best, builder)?);
    }
    Ok(results)
}

/// Extract with custom cost function
pub fn extract_with_cost<C>(
    egraph: &EGraph<Expr, ()>,
    root: Id,
    builder: &mut ExprBuilder,
    cost_fn: &mut C,
) -> Result<ExprId, String>
where
    C: CostFunction<Expr>,
{
    let extractor = Extractor::new(egraph, cost_fn);
    let (_, best) = extractor.find_best(root).map_err(|e| e.to_string())?;
    extract_expr(egraph, &best, builder)
}

/// Convert an ExprId to a RecExpr for e-graph insertion
pub fn expr_to_recexpr(interner: &Interner, expr: ExprId) -> RecExpr<Expr> {
    let mut recexpr = RecExpr::default();
    let mut id_map: HashMap<ExprId, Id> = HashMap::new();

    fn convert(
        interner: &Interner,
        expr: ExprId,
        recexpr: &mut RecExpr<Expr>,
        id_map: &mut HashMap<ExprId, Id>,
    ) -> Id {
        if let Some(&id) = id_map.get(&expr) {
            return id;
        }

        let e = interner.get(expr);
        let node = match e {
            Expr::Var(sym) => Expr::Var(*sym),
            Expr::Int(n) => Expr::Int(n.clone()),
            Expr::Rat(r) => Expr::Rat(r.clone()),
            Expr::Float(f) => Expr::Float(*f),
            Expr::Add(args) => {
                let ids: Vec<Id> = args.iter().map(|a| convert(interner, *a, recexpr, id_map)).collect();
                Expr::Add(ids.into())
            }
            Expr::Mul(args) => {
                let ids: Vec<Id> = args.iter().map(|a| convert(interner, *a, recexpr, id_map)).collect();
                Expr::Mul(ids.into())
            }
            Expr::Pow(base, exp) => {
                let b = convert(interner, *base, recexpr, id_map);
                let e = convert(interner, *exp, recexpr, id_map);
                Expr::Pow(b, e)
            }
            Expr::Fun(name, args) => {
                let ids: Vec<Id> = args.iter().map(|a| convert(interner, *a, recexpr, id_map)).collect();
                Expr::Fun(*name, ids.into())
            }
            Expr::Neg(e) => {
                let id = convert(interner, *e, recexpr, id_map);
                Expr::Neg(id)
            }
            Expr::Sub(a, b) => {
                let a_id = convert(interner, *a, recexpr, id_map);
                let b_id = convert(interner, *b, recexpr, id_map);
                Expr::Sub(a_id, b_id)
            }
            Expr::Div(a, b) => {
                let a_id = convert(interner, *a, recexpr, id_map);
                let b_id = convert(interner, *b, recexpr, id_map);
                Expr::Div(a_id, b_id)
            }
            Expr::Deriv(e, var) => {
                let id = convert(interner, *e, recexpr, id_map);
                Expr::Deriv(id, *var)
            }
            Expr::Integral(e, var, lo, hi) => {
                let id = convert(interner, *e, recexpr, id_map);
                Expr::Integral(
                    id,
                    *var,
                    lo.map(|l| convert(interner, l, recexpr, id_map)),
                    hi.map(|h| convert(interner, h, recexpr, id_map)),
                )
            }
            Expr::Limit(e, var, point, dir) => {
                let id = convert(interner, *e, recexpr, id_map);
                let p = convert(interner, *point, recexpr, id_map);
                Expr::Limit(id, *var, p, *dir)
            }
            Expr::Matrix(rows) => {
                let rows: Vec<Vec<Id>> = rows
                    .iter()
                    .map(|row| row.iter().map(|a| convert(interner, *a, recexpr, id_map)).collect())
                    .collect();
                Expr::Matrix(rows)
            }
            Expr::Piecewise(pairs) => {
                let pairs: Vec<(Id, Id)> = pairs
                    .iter()
                    .map(|(c, b)| {
                        (
                            convert(interner, *c, recexpr, id_map),
                            convert(interner, *b, recexpr, id_map),
                        )
                    })
                    .collect();
                Expr::Piecewise(pairs.into())
            }
        };

        let id = recexpr.add(node);
        id_map.insert(expr, id);
        id
    }

    convert(interner, expr, &mut recexpr, &mut id_map);
    recexpr
}

#[cfg(test)]
mod tests {
    use super::*;
    use egg::{EGraph, RecExpr};
    use chronos_core::{Expr, Interner, ExprBuilder};
    use chronos_core::symbol::intern;

    #[test]
    fn test_size_extractor() {
        let mut egraph: EGraph<Expr, ()> = EGraph::default();
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let x = intern("x");
        let expr = builder.add(&[builder.int(1), builder.var(x)]);

        let recexpr = expr_to_recexpr(&interner, expr);
        let root = egraph.add_expr(&recexpr);

        let extractor = Extractor::new(&egraph, SizeExtractor);
        let (cost, best) = extractor.find_best(root).unwrap();

        assert!(cost > 0);
        assert!(!best.as_ref().is_empty());
    }

    #[test]
    fn test_expr_to_recexpr() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let x = intern("x");
        let expr = builder.add(&[builder.int(1), builder.var(x)]);

        let recexpr = expr_to_recexpr(&interner, expr);
        assert!(!recexpr.as_ref().is_empty());
    }
}