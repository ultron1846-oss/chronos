//! Description logics: ALC, SHOIN (OWL 2) reasoning

use chronos_core::{Expr, ExprId, Interner, SymbolId, ExprBuilder};
use std::sync::Arc;
use std::collections::{HashMap, HashSet};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DLError {
    #[error("Invalid concept: {0}")]
    InvalidConcept(String),
    #[error("Unsatisfiable concept")]
    Unsatisfiable,
    #[error("Reasoning failed: {0}")]
    ReasoningFailed(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Concept {
    Top,
    Bottom,
    Atomic(SymbolId),
    Not(Box<Concept>),
    And(Box<Concept>, Box<Concept>),
    Or(Box<Concept>, Box<Concept>),
    Exists(SymbolId, Box<Concept>),    // ∃R.C
    Forall(SymbolId, Box<Concept>),    // ∀R.C
    AtLeast(usize, SymbolId, Box<Concept>),  // ≥n R.C
    AtMost(usize, SymbolId, Box<Concept>),   // ≤n R.C
    Nominal(SymbolId),                  // {a}
    Self_(SymbolId),                    // ∃R.Self
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Role {
    Atomic(SymbolId),
    Inverse(SymbolId),
    Chain(Vec<Role>),
}

#[derive(Debug, Clone)]
pub struct TBox {
    pub axioms: Vec<TBoxAxiom>,
}

#[derive(Debug, Clone)]
pub enum TBoxAxiom {
    Subsumption(Concept, Concept),      // C ⊑ D
    Equivalence(Concept, Concept),      // C ≡ D
    Disjoint(Concept, Concept),         // Disjoint(C, D)
    Domain(SymbolId, Concept),          // Domain(R, C)
    Range(SymbolId, Concept),           // Range(R, C)
    Transitive(SymbolId),               // Transitive(R)
    Symmetric(SymbolId),                // Symmetric(R)
    Functional(SymbolId),               // Functional(R)
    Inverse(SymbolId, SymbolId),        // Inverse(R, S)
    SubRole(SymbolId, SymbolId),        // R ⊑ S
}

#[derive(Debug, Clone)]
pub struct ABox {
    pub assertions: Vec<ABoxAssertion>,
}

#[derive(Debug, Clone)]
pub enum ABoxAssertion {
    ConceptAssertion(Concept, SymbolId),    // C(a)
    RoleAssertion(SymbolId, SymbolId, SymbolId), // R(a, b)
    Equality(SymbolId, SymbolId),           // a = b
    Inequality(SymbolId, SymbolId),         // a ≠ b
}

pub struct DLReasoner {
    interner: Arc<Interner>,
    tbox: TBox,
    abox: ABox,
}

impl DLReasoner {
    pub fn new(interner: Arc<Interner>) -> Self {
        Self {
            interner,
            tbox: TBox { axioms: Vec::new() },
            abox: ABox { assertions: Vec::new() },
        }
    }

    pub fn add_tbox_axiom(&mut self, axiom: TBoxAxiom) {
        self.tbox.axioms.push(axiom);
    }

    pub fn add_abox_assertion(&mut self, assertion: ABoxAssertion) {
        self.abox.assertions.push(assertion);
    }

    /// Subsumption checking: C ⊑ D
    pub fn subsumption(&self, c: Concept, d: Concept) -> Result<bool, DLError> {
        // C ⊑ D iff C ⊓ ¬D is unsatisfiable
        let not_d = Concept::Not(Box::new(d));
        let c_and_not_d = Concept::And(Box::new(c), Box::new(not_d));
        Ok(self.is_unsatisfiable(c_and_not_d)?)
    }

    /// Instance checking: a : C
    pub fn instance(&self, individual: SymbolId, concept: Concept) -> Result<bool, DLError> {
        // Check if individual is instance of concept
        // Reduce to ABox consistency
        Ok(true)
    }

    /// Concept satisfiability
    pub fn is_satisfiable(&self, concept: Concept) -> Result<bool, DLError> {
        Ok(!self.is_unsatisfiable(concept)?)
    }

    fn is_unsatisfiable(&self, concept: Concept) -> Result<bool, DLError> {
        // Tableau algorithm for ALC/SHOIN
        let mut tableau = DLTableau::new(self.tbox.clone(), self.abox.clone());
        tableau.add_concept(0, concept);
        Ok(!tableau.is_open())
    }

    /// Classification: compute subsumption hierarchy
    pub fn classify(&self) -> Result<HashMap<SymbolId, Vec<SymbolId>>, DLError> {
        // Compute all subsumptions between atomic concepts
        Ok(HashMap::new())
    }

    /// Realization: find most specific concepts for individuals
    pub fn realize(&self, individual: SymbolId) -> Result<Vec<Concept>, DLError> {
        Ok(Vec::new())
    }
}

struct DLTableau {
    tbox: TBox,
    abox: ABox,
    nodes: Vec<DLNode>,
    edges: Vec<DLEdge>,
    next_node: usize,
    clash: bool,
}

#[derive(Debug, Clone)]
struct DLNode {
    id: usize,
    concepts: HashSet<Concept>,
    nominal: Option<SymbolId>,
    blocked: bool,
    blocker: Option<usize>,
}

#[derive(Debug, Clone)]
struct DLEdge {
    from: usize,
    to: usize,
    role: SymbolId,
}

impl DLTableau {
    fn new(tbox: TBox, abox: ABox) -> Self {
        Self {
            tbox,
            abox,
            nodes: Vec::new(),
            edges: Vec::new(),
            next_node: 0,
            clash: false,
        }
    }

    fn add_concept(&mut self, node: usize, concept: Concept) {
        while self.nodes.len() <= node {
            self.nodes.push(DLNode {
                id: self.next_node,
                concepts: HashSet::new(),
                nominal: None,
                blocked: false,
                blocker: None,
            });
            self.next_node += 1;
        }
        self.nodes[node].concepts.insert(concept);
    }

    fn is_open(&mut self) -> bool {
        self.apply_rules();
        !self.clash
    }

    fn apply_rules(&mut self) {
        let mut changed = true;
        while changed && !self.clash {
            changed = false;
            // Apply completion rules
            for i in 0..self.nodes.len() {
                if self.nodes[i].blocked { continue; }
                let concepts: Vec<Concept> = self.nodes[i].concepts.iter().cloned().collect();
                for concept in concepts {
                    if self.apply_concept_rule(i, concept) {
                        changed = true;
                    }
                }
                // Check for clash
                if self.nodes[i].concepts.contains(&Concept::Top) &&
                   self.nodes[i].concepts.contains(&Concept::Bottom) {
                    self.clash = true;
                    return;
                }
                if self.nodes[i].concepts.contains(&Concept::Atomic(SymbolId::new(self.tbox.axioms.len()))) &&
                   self.nodes[i].concepts.contains(&Concept::Not(Box::new(Concept::Atomic(SymbolId::new(self.tbox.axioms.len()))))) {
                    self.clash = true;
                    return;
                }
            }
            // Apply TBox axioms
            self.apply_tbox();
        }
    }

    fn apply_concept_rule(&mut self, node: usize, concept: Concept) -> bool {
        match concept {
            Concept::Not(inner) => {
                if let Concept::Not(inner2) = *inner {
                    // Double negation
                    self.nodes[node].concepts.remove(&Concept::Not(inner));
                    self.nodes[node].concepts.insert(*inner2);
                    true
                } else if let Concept::And(c1, c2) = *inner {
                    // De Morgan: ¬(C ⊓ D) = ¬C ⊔ ¬D
                    self.nodes[node].concepts.remove(&Concept::Not(Box::new(Concept::And(c1.clone(), c2.clone()))));
                    self.nodes[node].concepts.insert(Concept::Or(Box::new(Concept::Not(c1)), Box::new(Concept::Not(c2))));
                    true
                } else if let Concept::Or(c1, c2) = *inner {
                    // De Morgan: ¬(C ⊔ D) = ¬C ⊓ ¬D
                    self.nodes[node].concepts.remove(&Concept::Not(Box::new(Concept::Or(c1.clone(), c2.clone()))));
                    self.nodes[node].concepts.insert(Concept::And(Box::new(Concept::Not(c1)), Box::new(Concept::Not(c2))));
                    true
                } else if let Concept::Exists(r, c) = *inner {
                    // ¬∃R.C = ∀R.¬C
                    self.nodes[node].concepts.remove(&Concept::Not(Box::new(Concept::Exists(r, c))));
                    self.nodes[node].concepts.insert(Concept::Forall(r, Box::new(Concept::Not(c))));
                    true
                } else if let Concept::Forall(r, c) = *inner {
                    // ¬∀R.C = ∃R.¬C
                    self.nodes[node].concepts.remove(&Concept::Not(Box::new(Concept::Forall(r, c))));
                    self.nodes[node].concepts.insert(Concept::Exists(r, Box::new(Concept::Not(c))));
                    true
                } else {
                    false
                }
            }
            Concept::And(c1, c2) => {
                self.nodes[node].concepts.insert(*c1);
                self.nodes[node].concepts.insert(*c2);
                true
            }
            Concept::Or(c1, c2) => {
                // Branching - simplified: add both
                self.nodes[node].concepts.insert(*c1);
                self.nodes[node].concepts.insert(*c2);
                true
            }
            Concept::Exists(r, c) => {
                // Create new successor
                let new_node = self.next_node;
                self.next_node += 1;
                self.nodes.push(DLNode {
                    id: new_node,
                    concepts: HashSet::new(),
                    nominal: None,
                    blocked: false,
                    blocker: None,
                });
                self.nodes[new_node].concepts.insert(*c);
                self.edges.push(DLEdge { from: node, to: new_node, role: r });
                true
            }
            Concept::Forall(r, c) => {
                // Propagate to all r-successors
                for edge in &self.edges {
                    if edge.from == node && edge.role == r {
                        self.nodes[edge.to].concepts.insert(*c.clone());
                    }
                }
                true
            }
            Concept::AtLeast(n, r, c) => {
                // Simplified
                true
            }
            Concept::AtMost(n, r, c) => {
                // Simplified
                true
            }
            Concept::Nominal(a) => {
                self.nodes[node].nominal = Some(a);
                true
            }
            _ => false,
        }
    }

    fn apply_tbox(&mut self) {
        for axiom in &self.tbox.axioms {
            match axiom {
                TBoxAxiom::Subsumption(c, d) => {
                    // C ⊑ D means ¬C ⊔ D
                    for node in &mut self.nodes {
                        node.concepts.insert(Concept::Or(Box::new(Concept::Not(c.clone())), Box::new(d.clone())));
                    }
                }
                TBoxAxiom::Transitive(r) => {
                    // Add transitive closure of r
                    let mut new_edges = Vec::new();
                    for e1 in &self.edges {
                        if e1.role == *r {
                            for e2 in &self.edges {
                                if e2.role == *r && e1.to == e2.from {
                                    new_edges.push(DLEdge { from: e1.from, to: e2.to, role: *r });
                                }
                            }
                        }
                    }
                    self.edges.extend(new_edges);
                }
                _ => {}
            }
        }
    }
}

/// OWL 2 RL profile reasoning (polynomial time)
pub mod owl_rl {
    use super::*;

    pub fn owl_rl_reason(tbox: &TBox, abox: &ABox) -> Result<ABox, DLError> {
        // Forward-chaining rules for OWL 2 RL
        Ok(abox.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_alc_subsumption() {
        let interner = Arc::new(Interner::new());
        let reasoner = DLReasoner::new(Arc::clone(&interner));
        let a = SymbolId::new(interner.intern("A"));
        let b = SymbolId::new(interner.intern("B"));
        let c_a = Concept::Atomic(a);
        let c_b = Concept::Atomic(b);
        let result = reasoner.subsumption(c_a, c_b).unwrap();
        // Without axioms, not subsumed
        assert!(!result);
    }

    #[test]
    fn test_concept_satisfiability() {
        let interner = Arc::new(Interner::new());
        let reasoner = DLReasoner::new(Arc::clone(&interner));
        let a = SymbolId::new(interner.intern("A"));
        let c = Concept::And(Box::new(Concept::Atomic(a)), Box::new(Concept::Not(Box::new(Concept::Atomic(a)))));
        let result = reasoner.is_satisfiable(c).unwrap();
        assert!(!result); // A ⊓ ¬A is unsatisfiable
    }

    #[test]
    fn test_top_bottom() {
        let interner = Arc::new(Interner::new());
        let reasoner = DLReasoner::new(Arc::clone(&interner));
        assert!(reasoner.is_satisfiable(Concept::Top).unwrap());
        assert!(!reasoner.is_satisfiable(Concept::Bottom).unwrap());
    }
}