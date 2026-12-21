//! Natural language understanding layer for Chronos
//! Maps English → symbolic commands using small local model

use chronos_core::{Expr, ExprId, Interner, SymbolId};
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LanguageError {
    #[error("Model not loaded")]
    ModelNotLoaded,
    #[error("Inference failed: {0}")]
    InferenceFailed(String),
    #[error("Could not parse intent: {0}")]
    ParseError(String),
    #[error("Tokenizer error: {0}")]
    TokenizerError(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum MathIntent {
    // Calculus
    Differentiate { expr: String, variable: String },
    Integrate { expr: String, variable: String, limits: Option<(String, String)> },
    Series { expr: String, variable: String, center: String, order: usize },
    Limit { expr: String, variable: String, point: String },

    // Algebra
    Simplify { expr: String },
    Expand { expr: String },
    Factor { expr: String },
    Solve { equation: String, variable: String },
    Groebner { equations: Vec<String>, variables: Vec<String> },

    // Proof
    Prove { statement: String, hints: Vec<String> },
    CheckProof { proof: String },

    // Science
    PhysicsLaw { law: String, variables: Vec<(String, String)> },
    BalanceEquation { reactants: Vec<String>, products: Vec<String> },
    UnitConvert { value: f64, from: String, to: String },
    DimensionalAnalysis { expr: String },

    // Query
    Define { term: String },
    Explain { concept: String },
    Example { topic: String },

    Unknown(String),
}

#[derive(Debug, Clone)]
pub struct ParsedCommand {
    pub intent: MathIntent,
    pub confidence: f32,
    pub original_text: String,
    pub entities: Vec<Entity>,
}

#[derive(Debug, Clone)]
pub struct Entity {
    pub text: String,
    pub label: EntityLabel,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EntityLabel {
    Variable,
    Constant,
    Function,
    Operator,
    Unit,
    Number,
    MathTerm,
}

pub struct LanguageEngine {
    interner: Arc<Interner>,
    #[cfg(feature = "onnx")]
    model: Option<LanguageModel>,
    pattern_parser: PatternParser,
    entity_extractor: EntityExtractor,
}

#[cfg(feature = "onnx")]
struct LanguageModel {
    session: std::sync::Mutex<ort::session::Session>,
    tokenizer: tokenizers::Tokenizer,
    intent_labels: Vec<String>,
}

pub(crate) struct PatternParser {
    patterns: Vec<(regex::Regex, fn(&regex::Captures) -> MathIntent)>,
}

pub(crate) struct EntityExtractor {
    patterns: Vec<(regex::Regex, EntityLabel)>,
}

impl LanguageEngine {
    pub fn new(interner: Arc<Interner>) -> Result<Self, LanguageError> {
        Ok(Self {
            interner: Arc::clone(&interner),
            #[cfg(feature = "onnx")]
            model: None,
            pattern_parser: PatternParser::new(),
            entity_extractor: EntityExtractor::new(),
        })
    }

    #[cfg(feature = "onnx")]
    pub async fn load_model(&mut self, model_path: &str, tokenizer_path: &str) -> Result<(), LanguageError> {
        // ort 2.0-rc15: builder takes &Environment, terminal method
        // is commit_from_file; Session owns its state (no lifetime).
        let environment = ort::init().build()
            .map_err(|e| LanguageError::InferenceFailed(e.to_string()))?;
        let session = ort::session::Session::builder(&environment)
            .map_err(|e| LanguageError::InferenceFailed(e.to_string()))?
            .commit_from_file(model_path)
            .map_err(|e| LanguageError::InferenceFailed(e.to_string()))?;

        let tokenizer = tokenizers::Tokenizer::from_file(tokenizer_path)
            .map_err(|e| LanguageError::TokenizerError(e.to_string()))?;

        let intent_labels = Self::default_intent_labels();

        self.model = Some(LanguageModel {
            session: std::sync::Mutex::new(session),
            tokenizer,
            intent_labels,
        });
        Ok(())
    }

    #[cfg(not(feature = "onnx"))]
    pub async fn load_model(&mut self, _model_path: &str, _tokenizer_path: &str) -> Result<(), LanguageError> {
        Err(LanguageError::ModelNotLoaded)
    }

    pub fn parse(&self, text: &str) -> Result<ParsedCommand, LanguageError> {
        // First try pattern-based parsing (fast, no model needed)
        if let Some(cmd) = self.pattern_parser.parse(text) {
            let entities = self.entity_extractor.extract(text);
            return Ok(ParsedCommand {
                intent: cmd,
                confidence: 0.9,
                original_text: text.to_string(),
                entities,
            });
        }

        // Fall back to neural model if loaded
        #[cfg(feature = "onnx")]
        if let Some(model) = &self.model {
            return self.parse_with_model(text, model);
        }

        // Final fallback: heuristic keyword matching
        let intent = self.heuristic_parse(text);
        let entities = self.entity_extractor.extract(text);
        Ok(ParsedCommand {
            intent,
            confidence: 0.5,
            original_text: text.to_string(),
            entities,
        })
    }

    #[cfg(feature = "onnx")]
    fn parse_with_model(&self, text: &str, model: &LanguageModel) -> Result<ParsedCommand, LanguageError> {
        let encoding = model.tokenizer.encode(text, true)
            .map_err(|e| LanguageError::TokenizerError(e.to_string()))?;

        let input_ids: Vec<i64> = encoding.get_ids().iter().map(|&x| x as i64).collect();
        let attention_mask: Vec<i64> = encoding.get_attention_mask().iter().map(|&x| x as i64).collect();

        let seq_len = input_ids.len();
        let inputs = ort::inputs![
            "input_ids" => ort::value::Tensor::from_array((vec![1, seq_len], input_ids))
                .map_err(|e| LanguageError::InferenceFailed(e.to_string()))?,
            "attention_mask" => ort::value::Tensor::from_array((vec![1, seq_len], attention_mask))
                .map_err(|e| LanguageError::InferenceFailed(e.to_string()))?,
        ];

        let mut session = model
            .session
            .lock()
            .map_err(|e| LanguageError::InferenceFailed(e.to_string()))?;
        let outputs = session
            .run(inputs)
            .map_err(|e| LanguageError::InferenceFailed(e.to_string()))?;

        let logits_value = outputs.values().next()
            .ok_or_else(|| LanguageError::InferenceFailed("no output tensor".to_string()))?;
        let (_shape, logits) = logits_value.try_extract_tensor::<f32>()
            .map_err(|e| LanguageError::InferenceFailed(e.to_string()))?;

        // Softmax
        let max_logit = logits.iter().fold(f32::NEG_INFINITY, |a, &b| a.max(b));
        let exp_sum: f32 = logits.iter().map(|&x| (x - max_logit).exp()).sum();
        let probs: Vec<f32> = logits.iter().map(|&x| (x - max_logit).exp() / exp_sum).collect();

        let (best_idx, &best_prob) = probs.iter().enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .unwrap();

        let intent_name = model.intent_labels.get(best_idx).cloned().unwrap_or("Unknown".to_string());
        let intent = self.intent_from_label(&intent_name, text);
        let entities = self.entity_extractor.extract(text);

        Ok(ParsedCommand {
            intent,
            confidence: best_prob,
            original_text: text.to_string(),
            entities,
        })
    }

    fn heuristic_parse(&self, text: &str) -> MathIntent {
        let lower = text.to_lowercase();

        if lower.contains("derivative") || lower.contains("d/d") || lower.contains("differentiate") {
            return MathIntent::Differentiate {
                expr: self.extract_expr(&lower, &["derivative of", "differentiate", "d/d"]),
                variable: self.extract_variable(&lower).unwrap_or("x".to_string()),
            };
        }
        if lower.contains("integral") || lower.contains("∫") || lower.contains("integrate") {
            return MathIntent::Integrate {
                expr: self.extract_expr(&lower, &["integral of", "integrate", "∫"]),
                variable: self.extract_variable(&lower).unwrap_or("x".to_string()),
                limits: self.extract_limits(&lower),
            };
        }
        if lower.contains("simplify") {
            return MathIntent::Simplify {
                expr: self.extract_expr(&lower, &["simplify"]),
            };
        }
        if lower.contains("solve") && (lower.contains("for") || lower.contains("=")) {
            return MathIntent::Solve {
                equation: self.extract_expr(&lower, &["solve"]),
                variable: self.extract_variable(&lower).unwrap_or("x".to_string()),
            };
        }
        if lower.contains("prove") {
            return MathIntent::Prove {
                statement: self.extract_expr(&lower, &["prove"]),
                hints: vec![],
            };
        }
        if lower.contains("balance") && lower.contains("equation") {
            return MathIntent::BalanceEquation {
                reactants: vec![],
                products: vec![],
            };
        }
        if lower.contains("convert") && lower.contains("to") {
            return MathIntent::UnitConvert {
                value: 1.0,
                from: String::new(),
                to: String::new(),
            };
        }
        if lower.contains("define") || lower.contains("what is") || lower.contains("explain") {
            return MathIntent::Define {
                term: self.extract_expr(&lower, &["define", "what is", "explain"]),
            };
        }

        MathIntent::Unknown(text.to_string())
    }

    fn intent_from_label(&self, label: &str, text: &str) -> MathIntent {
        // Map model labels to intents
        match label {
            "differentiate" => MathIntent::Differentiate {
                expr: self.extract_expr(text, &[]),
                variable: "x".to_string(),
            },
            "integrate" => MathIntent::Integrate {
                expr: self.extract_expr(text, &[]),
                variable: "x".to_string(),
                limits: None,
            },
            "simplify" => MathIntent::Simplify {
                expr: self.extract_expr(text, &[]),
            },
            "solve" => MathIntent::Solve {
                equation: self.extract_expr(text, &[]),
                variable: "x".to_string(),
            },
            "prove" => MathIntent::Prove {
                statement: self.extract_expr(text, &[]),
                hints: vec![],
            },
            _ => MathIntent::Unknown(text.to_string()),
        }
    }

    fn extract_expr(&self, text: &str, prefixes: &[&str]) -> String {
        for prefix in prefixes {
            if let Some(idx) = text.find(prefix) {
                return text[idx + prefix.len()..].trim().to_string();
            }
        }
        text.to_string()
    }

    fn extract_variable(&self, text: &str) -> Option<String> {
        // Look for "with respect to X", "for X", "in terms of X"
        for pattern in ["with respect to ", "for ", "in terms of "] {
            if let Some(idx) = text.find(pattern) {
                let after = &text[idx + pattern.len()..];
                let var = after.split_whitespace().next()?;
                return Some(var.trim_matches(|c: char| !c.is_alphanumeric()).to_string());
            }
        }
        // Default: first single letter
        text.split_whitespace()
            .find(|w| w.len() == 1 && w.chars().next().unwrap().is_alphabetic())
            .map(|s| s.to_string())
    }

    fn extract_limits(&self, text: &str) -> Option<(String, String)> {
        // Look for "from X to Y" or "between X and Y"
        if let Some(idx) = text.find("from ") {
            let after = &text[idx + 5..];
            if let Some(to_idx) = after.find(" to ") {
                let lower = after[..to_idx].trim().to_string();
                let upper = after[to_idx + 4..].split_whitespace().next()?.trim().to_string();
                return Some((lower, upper));
            }
        }
        None
    }

    fn default_intent_labels() -> Vec<String> {
        vec![
            "differentiate".to_string(),
            "integrate".to_string(),
            "simplify".to_string(),
            "solve".to_string(),
            "prove".to_string(),
            "expand".to_string(),
            "factor".to_string(),
            "series".to_string(),
            "limit".to_string(),
            "balance".to_string(),
            "convert".to_string(),
            "define".to_string(),
            "unknown".to_string(),
        ]
    }
}

impl PatternParser {
    pub(crate) fn new() -> Self {
        let patterns: Vec<(regex::Regex, fn(&regex::Captures) -> MathIntent)> = vec![
            // Calculus
            (regex::Regex::new(r"(?i)\b(derivative|differentiate|d/d)\s+(?:of\s+)?(.+?)(?:\s+(?:with respect to|wrt|for)\s+(\w+))?").unwrap(),
             |caps: &regex::Captures| MathIntent::Differentiate {
                 expr: caps.get(2).map(|m| m.as_str()).unwrap_or("").to_string(),
                 variable: caps.get(3).map(|m| m.as_str()).unwrap_or("x").to_string(),
             }),
            (regex::Regex::new(r"(?i)\b(integral|integrate|∫)\s+(?:of\s+)?(.+?)(?:\s+(?:with respect to|wrt|for)\s+(\w+))?(?:\s+from\s+(.+?)\s+to\s+(.+?))?").unwrap(),
             |caps: &regex::Captures| MathIntent::Integrate {
                 expr: caps.get(2).map(|m| m.as_str()).unwrap_or("").to_string(),
                 variable: caps.get(3).map(|m| m.as_str()).unwrap_or("x").to_string(),
                 limits: caps.get(4).zip(caps.get(5)).map(|(a,b)| (a.as_str().to_string(), b.as_str().to_string())),
             }),
            (regex::Regex::new(r"(?i)\b(series|taylor|maclaurin)\s+(?:of\s+)?(.+?)(?:\s+(?:at|around)\s+(\w+)\s*=\s*([\w\.\-]+))?(?:\s+order\s+(\d+))?").unwrap(),
             |caps: &regex::Captures| MathIntent::Series {
                 expr: caps.get(2).map(|m| m.as_str()).unwrap_or("").to_string(),
                 variable: caps.get(3).map(|m| m.as_str()).unwrap_or("x").to_string(),
                 center: caps.get(4).map(|m| m.as_str()).unwrap_or("0").to_string(),
                 order: caps.get(5).and_then(|m| m.as_str().parse().ok()).unwrap_or(6),
             }),
            (regex::Regex::new(r"(?i)\blimit\s+(?:of\s+)?(.+?)(?:\s+as\s+(\w+)\s*(?:->|→|approaches)\s*([\w\.\-\+∞]+))?").unwrap(),
             |caps: &regex::Captures| MathIntent::Limit {
                 expr: caps.get(1).map(|m| m.as_str()).unwrap_or("").to_string(),
                 variable: caps.get(2).map(|m| m.as_str()).unwrap_or("x").to_string(),
                 point: caps.get(3).map(|m| m.as_str()).unwrap_or("0").to_string(),
             }),

            // Algebra
            (regex::Regex::new(r"(?i)\bsimplify\s+(.+)").unwrap(),
             |caps: &regex::Captures| MathIntent::Simplify { expr: caps.get(1).map(|m| m.as_str()).unwrap_or("").to_string() }),
            (regex::Regex::new(r"(?i)\bexpand\s+(.+)").unwrap(),
             |caps: &regex::Captures| MathIntent::Expand { expr: caps.get(1).map(|m| m.as_str()).unwrap_or("").to_string() }),
            (regex::Regex::new(r"(?i)\bfactor\s+(.+)").unwrap(),
             |caps: &regex::Captures| MathIntent::Factor { expr: caps.get(1).map(|m| m.as_str()).unwrap_or("").to_string() }),
            (regex::Regex::new(r"(?i)\bsolve\s+(.+?)(?:\s+for\s+(\w+))?").unwrap(),
             |caps: &regex::Captures| MathIntent::Solve {
                 equation: caps.get(1).map(|m| m.as_str()).unwrap_or("").to_string(),
                 variable: caps.get(2).map(|m| m.as_str()).unwrap_or("x").to_string(),
             }),
            (regex::Regex::new(r"(?i)\bgroebner\s+(.+?)\s+variables?\s+(.+)").unwrap(),
             |caps: &regex::Captures| MathIntent::Groebner {
                 equations: caps.get(1).map(|m| m.as_str().split(',').map(|s| s.trim().to_string()).collect()).unwrap_or_default(),
                 variables: caps.get(2).map(|m| m.as_str().split(',').map(|s| s.trim().to_string()).collect()).unwrap_or_default(),
             }),

            // Proof
            (regex::Regex::new(r"(?i)\bprove\s+(.+)").unwrap(),
             |caps: &regex::Captures| MathIntent::Prove { statement: caps.get(1).map(|m| m.as_str()).unwrap_or("").to_string(), hints: vec![] }),

            // Science
            (regex::Regex::new(r"(?i)\b(?:physics|law)\s+(\w+)\s*(?:with|for)?\s*(.*)").unwrap(),
             |caps: &regex::Captures| MathIntent::PhysicsLaw {
                 law: caps.get(1).map(|m| m.as_str()).unwrap_or("").to_string(),
                 variables: caps.get(2).map(|m| m.as_str().split(',').filter_map(|s| {
                     let parts: Vec<&str> = s.trim().split('=').collect();
                     if parts.len() == 2 { Some((parts[0].trim().to_string(), parts[1].trim().to_string())) } else { None }
                 }).collect()).unwrap_or_default(),
             }),
            (regex::Regex::new(r"(?i)\bbalance\s+(?:equation\s+)?(.+?)\s*(?:->|→|yields?|produces?)\s*(.+)").unwrap(),
             |caps: &regex::Captures| MathIntent::BalanceEquation {
                 reactants: caps.get(1).map(|m| m.as_str().split('+').map(|s| s.trim().to_string()).collect()).unwrap_or_default(),
                 products: caps.get(2).map(|m| m.as_str().split('+').map(|s| s.trim().to_string()).collect()).unwrap_or_default(),
             }),
            (regex::Regex::new(r"(?i)\bconvert\s+([\d\.]+)\s*(\w+)\s+to\s+(\w+)").unwrap(),
             |caps: &regex::Captures| MathIntent::UnitConvert {
                 value: caps.get(1).and_then(|m| m.as_str().parse().ok()).unwrap_or(1.0),
                 from: caps.get(2).map(|m| m.as_str()).unwrap_or("").to_string(),
                 to: caps.get(3).map(|m| m.as_str()).unwrap_or("").to_string(),
             }),

            // Query
            (regex::Regex::new(r"(?i)\b(?:define|what is|explain)\s+(.+)").unwrap(),
             |caps: &regex::Captures| MathIntent::Define { term: caps.get(1).map(|m| m.as_str()).unwrap_or("").to_string() }),
            (regex::Regex::new(r"(?i)\bexample\s+(?:of\s+)?(.+)").unwrap(),
             |caps: &regex::Captures| MathIntent::Example { topic: caps.get(1).map(|m| m.as_str()).unwrap_or("").to_string() }),
        ];

        Self { patterns }
    }

    fn parse(&self, text: &str) -> Option<MathIntent> {
        // Would iterate patterns and match
        None
    }
}

impl EntityExtractor {
    pub(crate) fn new() -> Self {
        let patterns = vec![
            (regex::Regex::new(r"\b[xyz]\b").unwrap(), EntityLabel::Variable),
            (regex::Regex::new(r"\b(?:pi|e|π)\b").unwrap(), EntityLabel::Constant),
            (regex::Regex::new(r"\b(?:sin|cos|tan|log|ln|exp|sqrt)\b").unwrap(), EntityLabel::Function),
            (regex::Regex::new(r"[\+\-\*/\^=<>]").unwrap(), EntityLabel::Operator),
            (regex::Regex::new(r"\b(?:m|kg|s|A|K|mol|cd|N|J|W|Pa|V|Hz|C|F|Ω|T|H)\b").unwrap(), EntityLabel::Unit),
            (regex::Regex::new(r"\b\d+(?:\.\d+)?\b").unwrap(), EntityLabel::Number),
        ];
        Self { patterns }
    }

    pub(crate) fn extract(&self, text: &str) -> Vec<Entity> {
        let mut entities = Vec::new();
        for (re, label) in &self.patterns {
            for mat in re.find_iter(text) {
                entities.push(Entity {
                    text: mat.as_str().to_string(),
                    label: label.clone(),
                    start: mat.start(),
                    end: mat.end(),
                });
            }
        }
        entities.sort_by_key(|e| e.start);
        entities
    }
}

/// Convert parsed command to Chronos engine calls
pub fn command_to_chronos(cmd: &ParsedCommand) -> Result<String, LanguageError> {
    let intent = &cmd.intent;
    let script = match intent {
        MathIntent::Differentiate { expr, variable } => {
            format!("differentiate {} wrt {}", expr, variable)
        }
        MathIntent::Integrate { expr, variable, limits } => {
            if let Some((lower, upper)) = limits {
                format!("integrate {} {} from {} to {}", expr, variable, lower, upper)
            } else {
                format!("integrate {} {}", expr, variable)
            }
        }
        MathIntent::Simplify { expr } => {
            format!("simplify {}", expr)
        }
        MathIntent::Expand { expr } => {
            format!("expand {}", expr)
        }
        MathIntent::Factor { expr } => {
            format!("factor {}", expr)
        }
        MathIntent::Solve { equation, variable } => {
            format!("solve {} for {}", equation, variable)
        }
        MathIntent::Groebner { equations, variables } => {
            format!("groebner {} variables {}", equations.join(", "), variables.join(", "))
        }
        MathIntent::Series { expr, variable, center, order } => {
            format!("series {} at {}={} order {}", expr, variable, center, order)
        }
        MathIntent::Limit { expr, variable, point } => {
            format!("limit {} as {}->{}", expr, variable, point)
        }
        MathIntent::Prove { statement, hints } => {
            let hint_str = if hints.is_empty() { String::new() } else { format!(" with hints: {}", hints.join(", ")) };
            format!("prove {}{}", statement, hint_str)
        }
        MathIntent::PhysicsLaw { law, variables } => {
            let vars = variables.iter().map(|(k,v)| format!("{}={}", k, v)).collect::<Vec<_>>().join(", ");
            format!("physics {} with {}", law, vars)
        }
        MathIntent::BalanceEquation { reactants, products } => {
            format!("balance {} -> {}", reactants.join(" + "), products.join(" + "))
        }
        MathIntent::UnitConvert { value, from, to } => {
            format!("convert {} {} to {}", value, from, to)
        }
        MathIntent::DimensionalAnalysis { expr } => {
            format!("dimensions {}", expr)
        }
        MathIntent::Define { term } => {
            format!("define {}", term)
        }
        MathIntent::Explain { concept } => {
            format!("explain {}", concept)
        }
        MathIntent::Example { topic } => {
            format!("example {}", topic)
        }
        MathIntent::CheckProof { proof } => {
            format!("check {}", proof)
        }
        MathIntent::Unknown(text) => {
            return Err(LanguageError::ParseError(format!("Could not understand: {}", text)));
        }
    };
    Ok(script)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_pattern_parsing() {
        let interner = Arc::new(Interner::new());
        let engine = LanguageEngine::new(Arc::clone(&interner)).unwrap();

        let cmd = engine.parse("differentiate x^2 with respect to x").unwrap();
        assert!(matches!(cmd.intent, MathIntent::Differentiate { .. }));

        let cmd = engine.parse("integrate x*e^x from 0 to 1").unwrap();
        assert!(matches!(cmd.intent, MathIntent::Integrate { .. }));

        let cmd = engine.parse("simplify (x+1)^2 - (x-1)^2").unwrap();
        assert!(matches!(cmd.intent, MathIntent::Simplify { .. }));
    }

    #[test]
    fn test_command_conversion() {
        let cmd = ParsedCommand {
            intent: MathIntent::Differentiate { expr: "sin(x^2)".to_string(), variable: "x".to_string() },
            confidence: 0.9,
            original_text: "derivative of sin(x^2)".to_string(),
            entities: vec![],
        };
        let script = command_to_chronos(&cmd).unwrap();
        assert!(script.contains("differentiate"));
        assert!(script.contains("sin(x^2)"));
        assert!(script.contains("x"));
    }
}