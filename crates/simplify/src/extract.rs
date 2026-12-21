// Extraction: pick the smallest expression (by node count) from each
// e-class, bottom-up with a cycle guard, then materialize it as a
// `RecExpr` via egg's `Language::build_recexpr`.
//
// E-classes can be cyclic (e.g. the class of `x` also contains
// `x + 0`, whose child is the class of `x` itself), so costing uses a
// visiting set: a branch back into an in-progress class costs
// infinity and is never chosen when a finite alternative exists.
// Every class contains at least one node from the original (acyclic)
// input term, so a finite-cost choice always exists, and chosen
// children have strictly smaller costs than their parents, which
// guarantees `build_recexpr` terminates.

use crate::analysis::ConstantFoldAnalysis;
use crate::lang::MathLang;
use egg::{EGraph, Id, Language, RecExpr};
use std::collections::{HashMap, HashSet};

const INF: usize = usize::MAX / 4;

fn class_cost(
    egraph: &EGraph<MathLang, ConstantFoldAnalysis>,
    id: Id,
    memo: &mut HashMap<Id, usize>,
    visiting: &mut HashSet<Id>,
) -> usize {
    let id = egraph.find(id);
    if let Some(&c) = memo.get(&id) {
        return c;
    }
    if !visiting.insert(id) {
        return INF;
    }
    let mut best = INF;
    for node in &egraph[id].nodes {
        let mut total = 1usize;
        let mut ok = true;
        for child in node.children() {
            let c = class_cost(egraph, *child, memo, visiting);
            if c >= INF {
                ok = false;
                break;
            }
            total = total.saturating_add(c);
        }
        if ok && total < best {
            best = total;
        }
    }
    visiting.remove(&id);
    if best >= INF {
        // Defensive fallback (should not happen: the original term
        // always provides an acyclic representative).
        let n_children = egraph[id]
            .nodes
            .first()
            .map(|n| n.children().len())
            .unwrap_or(0);
        best = 1 + n_children;
    }
    memo.insert(id, best);
    best
}

fn pick(
    egraph: &EGraph<MathLang, ConstantFoldAnalysis>,
    id: Id,
    memo: &HashMap<Id, usize>,
) -> MathLang {
    let id = egraph.find(id);
    let mut best: Option<(usize, MathLang)> = None;
    for node in &egraph[id].nodes {
        let mut total = 1usize;
        for child in node.children() {
            let c = memo.get(&egraph.find(*child)).copied().unwrap_or(1);
            total = total.saturating_add(c);
        }
        if best.as_ref().map(|(bc, _)| total < *bc).unwrap_or(true) {
            best = Some((total, node.clone()));
        }
    }
    best.expect("e-class always has at least one node").1
}

/// Extract the smallest equivalent expression for `root`.
pub fn extract_best(
    egraph: &EGraph<MathLang, ConstantFoldAnalysis>,
    root: Id,
) -> RecExpr<MathLang> {
    let mut memo: HashMap<Id, usize> = HashMap::new();
    let mut visiting: HashSet<Id> = HashSet::new();
    let root = egraph.find(root);
    class_cost(egraph, root, &mut memo, &mut visiting);
    let root_node = pick(egraph, root, &memo);
    root_node.build_recexpr(|id| pick(egraph, id, &memo))
}
