//! Premise selection for large theory contexts

use chronos_core::{Expr, ExprId, Interner, SymbolId};
use std::sync::Arc;
use std::collections::{HashMap, HashSet};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PremiseSelError {
    #[error("No premises available")]
    NoPremises,
    #[error("Encoding failed: {0}")]
    EncodingFailed(String),
    #[error("Selection failed: {0}")]
    SelectionFailed(String),
    #[error(transparent)]
    Inference(#[from] crate::onnx::OnnxError),
}

pub struct PremiseSelector {
    interner: Arc<Interner>,
    model: Option<crate::onnx::PremiseSelectionModel>,
    encoder: Box<dyn PremiseEncoder>,
    premise_db: PremiseDatabase,
    max_premises: usize,
}

pub trait PremiseEncoder {
    fn encode_goal(&self, goal: ExprId) -> Vec<f32>;
    fn encode_premise(&self, premise: ExprId) -> Vec<f32>;
}

impl PremiseSelector {
    pub fn new(interner: Arc<Interner>) -> Result<Self, PremiseSelError> {
        let encoder_interner = Arc::clone(&interner);
        Ok(Self {
            interner,
            model: None,
            encoder: Box::new(TfidfEncoder::new(encoder_interner)),
            premise_db: PremiseDatabase::new(),
            max_premises: 64,
        })
    }

    pub fn add_premise(&mut self, premise: ExprId, metadata: PremiseMetadata) {
        self.premise_db.add(premise, metadata);
    }

    pub fn add_premises(&mut self, premises: Vec<(ExprId, PremiseMetadata)>) {
        for (p, m) in premises {
            self.premise_db.add(p, m);
        }
    }

    pub fn select(&self, goal: ExprId, candidates: &[ExprId], k: usize) -> Result<Vec<ExprId>, PremiseSelError> {
        if candidates.is_empty() {
            return Err(PremiseSelError::NoPremises);
        }

        if let Some(model) = &self.model {
            self.select_neural(goal, candidates, k, model)
        } else {
            self.select_heuristic(goal, candidates, k)
        }
    }

    fn select_neural(&self, goal: ExprId, candidates: &[ExprId], k: usize, model: &crate::onnx::PremiseSelectionModel) -> Result<Vec<ExprId>, PremiseSelError> {
        let goal_emb = self.encoder.encode_goal(goal);
        let mut scored = Vec::new();

        for cand in candidates {
            let prem_emb = self.encoder.encode_premise(*cand);
            let scores = model.score(&goal_emb, &[prem_emb])?;
            scored.push((*cand, scores[0]));
        }

        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        Ok(scored.into_iter().take(k).map(|(p, _)| p).collect())
    }

    fn select_heuristic(&self, goal: ExprId, candidates: &[ExprId], k: usize) -> Result<Vec<ExprId>, PremiseSelError> {
        let goal_str = chronos_core::pretty::to_ascii(&self.interner, goal);
        let goal_symbols: HashSet<SymbolId> = self.extract_symbols(goal);

        let mut scored = Vec::new();
        for cand in candidates {
            let cand_str = chronos_core::pretty::to_ascii(&self.interner, *cand);
            let cand_symbols: HashSet<SymbolId> = self.extract_symbols(*cand);

            // Symbol overlap score
            let overlap = goal_symbols.intersection(&cand_symbols).count() as f32;
            let goal_size = goal_symbols.len() as f32;
            let cand_size = cand_symbols.len() as f32;

            let jaccard = if goal_size + cand_size - overlap > 0.0 {
                overlap / (goal_size + cand_size - overlap)
            } else { 0.0 };

            // Structural similarity
            let struct_sim = self.structural_similarity(&goal_str, &cand_str);

            // TF-IDF style scoring
            let tfidf = self.tfidf_score(&goal_str, &cand_str);

            let score = 0.4 * jaccard + 0.3 * struct_sim + 0.3 * tfidf;
            scored.push((*cand, score));
        }

        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        Ok(scored.into_iter().take(k).map(|(p, _)| p).collect())
    }

    fn extract_symbols(&self, expr: ExprId) -> HashSet<SymbolId> {
        let mut symbols = HashSet::new();
        self.collect_symbols(expr, &mut symbols);
        symbols
    }

    fn collect_symbols(&self, expr: ExprId, symbols: &mut HashSet<SymbolId>) {
        // Extract all symbols from expression
        // Simplified
    }

    fn structural_similarity(&self, s1: &str, s2: &str) -> f32 {
        // Tree edit distance approximation
        let ops1: HashSet<&str> = s1.split(|c: char| !c.is_alphanumeric()).collect();
        let ops2: HashSet<&str> = s2.split(|c: char| !c.is_alphanumeric()).collect();

        let intersection = ops1.intersection(&ops2).count() as f32;
        let union = ops1.union(&ops2).count() as f32;

        if union > 0.0 { intersection / union } else { 0.0 }
    }

    fn tfidf_score(&self, goal: &str, cand: &str) -> f32 {
        // Simple TF-IDF style scoring
        let goal_terms: HashSet<&str> = goal.split(|c: char| !c.is_alphanumeric()).collect();
        let cand_terms: HashSet<&str> = cand.split(|c: char| !c.is_alphanumeric()).collect();

        let common = goal_terms.intersection(&cand_terms).count() as f32;
        if common > 0.0 {
            common / (goal_terms.len() as f32).sqrt() / (cand_terms.len() as f32).sqrt()
        } else { 0.0 }
    }
}

struct TfidfEncoder {
    interner: Arc<Interner>,
    idf: HashMap<String, f32>,
    doc_count: usize,
}

impl TfidfEncoder {
    fn new(interner: Arc<Interner>) -> Self {
        Self {
            interner,
            idf: HashMap::new(),
            doc_count: 0,
        }
    }
}

impl PremiseEncoder for TfidfEncoder {
    fn encode_goal(&self, goal: ExprId) -> Vec<f32> {
        self.encode_expr(goal)
    }

    fn encode_premise(&self, premise: ExprId) -> Vec<f32> {
        self.encode_expr(premise)
    }
}

impl TfidfEncoder {
    fn encode_expr(&self, expr: ExprId) -> Vec<f32> {
        // Simple TF-IDF vector
        vec![0.0; 512]
    }
}

#[derive(Debug, Clone)]
pub struct PremiseMetadata {
    pub name: String,
    pub category: String,
    pub tags: Vec<String>,
    pub proof_status: ProofStatus,
    pub usage_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofStatus {
    Proven,
    Conjecture,
    Axiom,
    Lemma,
    Theorem,
}

struct PremiseDatabase {
    premises: HashMap<ExprId, PremiseMetadata>,
    index: HashMap<String, Vec<ExprId>>, // symbol -> premises
}

impl PremiseDatabase {
    fn new() -> Self {
        Self {
            premises: HashMap::new(),
            index: HashMap::new(),
        }
    }

    fn add(&mut self, premise: ExprId, metadata: PremiseMetadata) {
        self.premises.insert(premise, metadata);
    }

    fn get_by_symbol(&self, symbol: &str) -> Vec<ExprId> {
        self.index.get(symbol).cloned().unwrap_or_default()
    }
}

/// Relevance scoring for premises
pub mod relevance {
    use super::*;

    pub fn compute_relevance(goal: ExprId, premise: ExprId, interner: Arc<Interner>) -> f32 {
        let goal_str = chronos_core::pretty::to_ascii(&interner, goal);
        let prem_str = chronos_core::pretty::to_ascii(&interner, premise);

        // Multiple similarity measures
        let sym_overlap = symbol_overlap(&goal_str, &prem_str);
        let struct_sim = structural_similarity(&goal_str, &prem_str);
        let semantic_sim = semantic_similarity(&goal_str, &prem_str);

        0.4 * sym_overlap + 0.3 * struct_sim + 0.3 * semantic_sim
    }

    fn symbol_overlap(s1: &str, s2: &str) -> f32 {
        let syms1: HashSet<&str> = s1.split(|c: char| !c.is_alphanumeric()).collect();
        let syms2: HashSet<&str> = s2.split(|c: char| !c.is_alphanumeric()).collect();

        let inter = syms1.intersection(&syms2).count() as f32;
        let union = syms1.union(&syms2).count() as f32;
        if union > 0.0 { inter / union } else { 0.0 }
    }

    fn structural_similarity(s1: &str, s2: &str) -> f32 {
        // Compare expression tree structures
        let ops1: Vec<&str> = s1.matches(|c: char| "+-*/^=<>!&|".contains(c)).collect();
        let ops2: Vec<&str> = s2.matches(|c: char| "+-*/^=<>!&|".contains(c)).collect();

        let inter = ops1.iter().filter(|o| ops2.contains(o)).count() as f32;
        let union = (ops1.len() + ops2.len()) as f32;
        if union > 0.0 { inter / union } else { 0.0 }
    }

    fn semantic_similarity(s1: &str, s2: &str) -> f32 {
        // Would use embeddings in practice
        0.0
    }
}

/// Active premise selection (learning to rank)
pub mod active {
    use super::*;

    pub struct ActiveSelector {
        selector: PremiseSelector,
        feedback: HashMap<ExprId, Vec<ExprId>>, // goal -> selected premises
    }

    impl ActiveSelector {
        pub fn new(selector: PremiseSelector) -> Self {
            Self {
                selector,
                feedback: HashMap::new(),
            }
        }

        pub fn record_feedback(&mut self, goal: ExprId, selected: &[ExprId], successful: bool) {
            if successful {
                self.feedback.insert(goal, selected.to_vec());
            }
        }

        pub fn select_with_feedback(&self, goal: ExprId, candidates: &[ExprId], k: usize) -> Result<Vec<ExprId>, PremiseSelError> {
            // Use historical feedback to boost selection
            self.selector.select(goal, candidates, k)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_premise_selector_creation() {
        let interner = Arc::new(Interner::new());
        let selector = PremiseSelector::new(Arc::clone(&interner)).unwrap();
    }

    #[test]
    fn test_heuristic_selection() {
        fn eq(interner: &mut Interner, lhs: &str, rhs: &str) -> ExprId {
            let l = chronos_parser::parse_auto(interner, lhs).unwrap();
            let r = chronos_parser::parse_auto(interner, rhs).unwrap();
            let mut b = chronos_core::ExprBuilder::new(interner);
            b.fun(chronos_core::symbol::intern("="), &[l, r])
        }

        let mut intern = Interner::new();
        let goal = eq(&mut intern, "x + y", "y + x");
        let candidates = vec![
            eq(&mut intern, "a + b", "b + a"),
            eq(&mut intern, "x * y", "y * x"),
            eq(&mut intern, "sin(x)^2 + cos(x)^2", "1"),
        ];
        let interner = Arc::new(intern);
        let selector = PremiseSelector::new(Arc::clone(&interner)).unwrap();

        let selected = selector.select(goal, &candidates, 2).unwrap();
        assert_eq!(selected.len(), 2);
    }
}