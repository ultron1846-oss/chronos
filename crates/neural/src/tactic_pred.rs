//! Tactic prediction using neural models

use chronos_core::{Expr, ExprId, Interner, SymbolId};
use std::sync::Arc;
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TacticPredError {
    #[error("Model not loaded")]
    ModelNotLoaded,
    #[error("Encoding failed: {0}")]
    EncodingFailed(String),
    #[error("Prediction failed: {0}")]
    PredictionFailed(String),
    #[error(transparent)]
    Inference(#[from] crate::onnx::OnnxError),
}

#[derive(Debug, Clone)]
pub struct TacticPrediction {
    pub tactic: String,
    pub confidence: f32,
    pub args: Vec<String>,
}

pub struct TacticPredictor {
    interner: Arc<Interner>,
    model: Option<crate::onnx::TacticPredictionModel>,
    encoder: Box<dyn Encoder>,
    tactic_vocab: Vec<String>,
    max_context: usize,
}

pub trait Encoder {
    fn encode_goal(&self, goal: ExprId) -> Vec<f32>;
    fn encode_context(&self, context: &[ExprId]) -> Vec<f32>;
    fn encode_tactic(&self, tactic: &str, args: &[String]) -> Vec<f32>;
}

impl TacticPredictor {
    pub fn new(interner: Arc<Interner>) -> Result<Self, TacticPredError> {
        let encoder_interner = Arc::clone(&interner);
        Ok(Self {
            interner,
            model: None,
            encoder: Box::new(StructuralEncoder::new(encoder_interner)),
            tactic_vocab: Self::default_tactics(),
            max_context: 10,
        })
    }

    fn default_tactics() -> Vec<String> {
        vec![
            "rw".to_string(),
            "simp".to_string(),
            "linarith".to_string(),
            "ring".to_string(),
            "field".to_string(),
            "norm_num".to_string(),
            "induction".to_string(),
            "cases".to_string(),
            "apply".to_string(),
            "intro".to_string(),
            "split".to_string(),
            "constructor".to_string(),
            "tauto".to_string(),
            "nlinarith".to_string(),
            "omega".to_string(),
        ]
    }

    pub fn load_model(&mut self, model_path: &str, vocab_path: &str) -> Result<(), TacticPredError> {
        self.model = Some(crate::onnx::TacticPredictionModel::load(model_path, vocab_path)
            .map_err(|e| TacticPredError::PredictionFailed(e.to_string()))?);

        // Load vocab
        self.tactic_vocab = std::fs::read_to_string(vocab_path)
            .map_err(|e| TacticPredError::EncodingFailed(e.to_string()))?
            .lines()
            .map(|s| s.to_string())
            .collect();

        Ok(())
    }

    pub fn predict(&self, goal: ExprId, context: &[ExprId]) -> Result<Vec<(String, f32)>, TacticPredError> {
        if let Some(model) = &self.model {
            let goal_emb = self.encoder.encode_goal(goal);
            let ctx_emb = self.encoder.encode_context(context);
            model.predict(&goal_emb, &ctx_emb)
                .map_err(|e| TacticPredError::PredictionFailed(e.to_string()))
        } else {
            // Fallback to heuristic prediction
            self.heuristic_predict(goal, context)
        }
    }

    fn heuristic_predict(&self, goal: ExprId, context: &[ExprId]) -> Result<Vec<(String, f32)>, TacticPredError> {
        let goal_str = chronos_core::pretty::to_ascii(&self.interner, goal);
        let mut predictions = Vec::new();

        // Simple heuristics based on goal structure
        if goal_str.contains("=") || goal_str.contains("==") {
            predictions.push(("rw".to_string(), 0.8));
            predictions.push(("simp".to_string(), 0.7));
        }
        if goal_str.contains(">") || goal_str.contains("<") || goal_str.contains("+") || goal_str.contains("-") {
            predictions.push(("linarith".to_string(), 0.9));
            predictions.push(("nlinarith".to_string(), 0.6));
        }
        if goal_str.contains("*") || goal_str.contains("^") {
            predictions.push(("ring".to_string(), 0.8));
            predictions.push(("field".to_string(), 0.5));
        }
        if goal_str.parse::<i64>().is_ok() || goal_str.contains("Num") {
            predictions.push(("norm_num".to_string(), 0.9));
        }
        if goal_str.contains("∀") || goal_str.contains("∃") || goal_str.contains("Inductive") {
            predictions.push(("induction".to_string(), 0.7));
            predictions.push(("cases".to_string(), 0.6));
        }

        // Sort by confidence
        predictions.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        Ok(predictions)
    }

    pub fn predict_with_args(&self, goal: ExprId, context: &[ExprId]) -> Result<Vec<TacticPrediction>, TacticPredError> {
        let base = self.predict(goal, context)?;
        Ok(base.into_iter().map(|(tactic, conf)| TacticPrediction {
            tactic,
            confidence: conf,
            args: vec![],
        }).collect())
    }
}

/// Structural encoder using tree-based features
struct StructuralEncoder {
    interner: Arc<Interner>,
    feature_dim: usize,
}

impl StructuralEncoder {
    fn new(interner: Arc<Interner>) -> Self {
        Self {
            interner,
            feature_dim: 256,
        }
    }
}

impl Encoder for StructuralEncoder {
    fn encode_goal(&self, goal: ExprId) -> Vec<f32> {
        let mut features = vec![0.0; self.feature_dim];
        self.extract_features(goal, &mut features);
        features
    }

    fn encode_context(&self, context: &[ExprId]) -> Vec<f32> {
        let mut features = vec![0.0; self.feature_dim];
        for (i, ctx) in context.iter().enumerate().take(5) {
            let ctx_features = self.encode_goal(*ctx);
            for (j, &f) in ctx_features.iter().enumerate() {
                if j < self.feature_dim {
                    features[j] += f * (0.5_f32).powi(i as i32);
                }
            }
        }
        features
    }

    fn encode_tactic(&self, tactic: &str, args: &[String]) -> Vec<f32> {
        let mut features = vec![0.0; self.feature_dim];
        // Hash tactic name
        for (i, b) in tactic.bytes().enumerate() {
            if i < self.feature_dim {
                features[i] = b as f32 / 255.0;
            }
        }
        // Encode args
        for (i, arg) in args.iter().enumerate() {
            for (j, b) in arg.bytes().enumerate() {
                let idx = (i + 1) * 10 + j;
                if idx < self.feature_dim {
                    features[idx] = b as f32 / 255.0;
                }
            }
        }
        features
    }
}

impl StructuralEncoder {
    fn extract_features(&self, expr: ExprId, features: &mut [f32]) {
        // Extract structural features from expression
        // Node types, depth, operators, etc.
        let expr_str = chronos_core::pretty::to_ascii(&self.interner, expr);

        // Simple bag-of-words / n-gram features
        let operators = ["+", "-", "*", "/", "^", "=", "<", ">", "<=", ">=", "&&", "||", "!", "sin", "cos", "exp", "log"];
        for (i, op) in operators.iter().enumerate() {
            if i < features.len() {
                features[i] = expr_str.matches(op).count() as f32;
            }
        }

        // Depth feature
        if features.len() > operators.len() {
            features[operators.len()] = self.estimate_depth(expr) as f32;
        }

        // Size feature
        if features.len() > operators.len() + 1 {
            features[operators.len() + 1] = expr_str.len() as f32;
        }
    }

    fn estimate_depth(&self, expr: ExprId) -> usize {
        // Estimate expression tree depth
        1
    }
}

/// Transformer-based encoder (for when model is available)
#[cfg(feature = "onnx")]
pub struct TransformerEncoder {
    interner: Arc<Interner>,
    model_path: String,
    tokenizer: tokenizers::Tokenizer,
}

#[cfg(feature = "onnx")]
impl TransformerEncoder {
    pub fn new(interner: Arc<Interner>, model_path: &str) -> Result<Self, TacticPredError> {
        let tokenizer = tokenizers::Tokenizer::from_file(model_path)
            .map_err(|e| TacticPredError::EncodingFailed(e.to_string()))?;
        Ok(Self {
            interner,
            model_path: model_path.to_string(),
            tokenizer,
        })
    }
}

#[cfg(feature = "onnx")]
impl Encoder for TransformerEncoder {
    fn encode_goal(&self, goal: ExprId) -> Vec<f32> {
        let text = chronos_core::pretty::to_ascii(&self.interner, goal);
        let encoding = self.tokenizer.encode(text, true).unwrap();
        // Get embeddings from transformer
        vec![0.0; 768] // Placeholder
    }

    fn encode_context(&self, context: &[ExprId]) -> Vec<f32> {
        vec![0.0; 768]
    }

    fn encode_tactic(&self, tactic: &str, args: &[String]) -> Vec<f32> {
        vec![0.0; 768]
    }
}

/// Multi-task predictor (tactic + args + success probability)
pub struct MultiTaskPredictor {
    interner: Arc<Interner>,
    tactic_predictor: TacticPredictor,
    arg_predictor: ArgPredictor,
    success_predictor: SuccessPredictor,
}

struct ArgPredictor;
impl ArgPredictor {
    fn predict(&self, goal: ExprId, tactic: &str) -> Vec<String> {
        vec![]
    }
}

struct SuccessPredictor;
impl SuccessPredictor {
    fn predict(&self, goal: ExprId, tactic: &str) -> f32 {
        0.5
    }
}

impl MultiTaskPredictor {
    pub fn new(interner: Arc<Interner>) -> Result<Self, TacticPredError> {
        Ok(Self {
            interner: Arc::clone(&interner),
            tactic_predictor: TacticPredictor::new(Arc::clone(&interner))?,
            arg_predictor: ArgPredictor,
            success_predictor: SuccessPredictor,
        })
    }

    pub fn predict_full(&self, goal: ExprId, context: &[ExprId]) -> Result<FullPrediction, TacticPredError> {
        let tactics = self.tactic_predictor.predict(goal, context)?;
        let mut predictions = Vec::new();

        for (tactic, conf) in tactics.into_iter().take(5) {
            let args = self.arg_predictor.predict(goal, &tactic);
            let success = self.success_predictor.predict(goal, &tactic);
            predictions.push(TacticPrediction {
                tactic,
                confidence: conf * success,
                args,
            });
        }

        predictions.sort_by(|a, b| b.confidence.partial_cmp(&a.confidence).unwrap());
        Ok(FullPrediction { predictions })
    }
}

#[derive(Debug, Clone)]
pub struct FullPrediction {
    pub predictions: Vec<TacticPrediction>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_tactic_predictor_creation() {
        let interner = Arc::new(Interner::new());
        let predictor = TacticPredictor::new(Arc::clone(&interner)).unwrap();
    }

    #[test]
    fn test_heuristic_predict() {
        let mut intern = Interner::new();
        let lhs = chronos_parser::parse_auto(&mut intern, "x + y").unwrap();
        let rhs = chronos_parser::parse_auto(&mut intern, "y + x").unwrap();
        let goal = {
            let mut b = chronos_core::ExprBuilder::new(&mut intern);
            b.fun(chronos_core::symbol::intern("="), &[lhs, rhs])
        };
        let interner = Arc::new(intern);
        let predictor = TacticPredictor::new(Arc::clone(&interner)).unwrap();
        let preds = predictor.heuristic_predict(goal, &[]).unwrap();
        assert!(!preds.is_empty());
    }
}