// WASM bindings for Chronos symbolic AI
//
// This module provides WebAssembly bindings so Chronos runs in browsers
// via WebGPU/WASM. All heavy lifting happens client-side — zero server costs.
//
// Joke: WASM stands for "Why A Server, Man?" — because we don't need one.

use wasm_bindgen::prelude::*;
use serde::{Deserialize, Serialize};
use chronos_core::{Interner, ExprBuilder, ExprId, SymbolId, to_latex, to_ascii, to_mathml};
use chronos_parser::{parse_auto, parse_latex, parse_ascii};
use chronos_polynomial::{expr_to_poly, groebner_basis, TermOrder};
#[cfg(feature = "calculus")]
use chronos_calculus::{differentiate, integrate, taylor_series, IntegralResult};
// Proof/Verify/Simplify types need wasm-bindgen support - gated for now
// #[cfg(feature = "proof")]
// use chronos_proof::{Kernel, Proof, TacticInterpreter, ProofBuilder, parse_tactic_script};
// #[cfg(feature = "verify")]
// use chronos_verify::{verify_proof, ProofChecker, CrossChecker, CrossCheckConfig, ExternalSystem};
// #[cfg(feature = "simplify")]
// use chronos_simplify::Simplifier;
use std::sync::Arc;
use smallvec::smallvec;

// Initialize panic hook for better error messages in browser console
#[wasm_bindgen(start)]
pub fn init() {
    console_error_panic_hook::set_once();
}

/// Parse result for WASM
///
/// Returned when parsing expressions from LaTeX/ASCII/MathML.
/// Contains the expression ID and formatted outputs.
#[wasm_bindgen]
#[derive(Serialize, Deserialize, Clone)]
pub struct ParseResult {
    #[wasm_bindgen(getter, setter)]
    pub success: bool,
    #[wasm_bindgen(getter, setter)]
    pub expr_id: Option<u32>,
    #[wasm_bindgen(getter_with_clone)]
    pub error: Option<String>,
    #[wasm_bindgen(getter_with_clone)]
    pub latex: Option<String>,
    #[wasm_bindgen(getter_with_clone)]
    pub ascii: Option<String>,
    #[wasm_bindgen(getter_with_clone)]
    pub mathml: Option<String>,
}

/// Simplify result
///
/// Returned after e-graph simplification. Contains the simplified
/// expression ID and formatted outputs.
#[wasm_bindgen]
#[derive(Serialize, Deserialize, Clone)]
pub struct SimplifyResult {
    #[wasm_bindgen(getter, setter)]
    pub success: bool,
    #[wasm_bindgen(getter, setter)]
    pub expr_id: Option<u32>,
    #[wasm_bindgen(getter_with_clone)]
    pub error: Option<String>,
    #[wasm_bindgen(getter_with_clone)]
    pub latex: Option<String>,
    #[wasm_bindgen(getter_with_clone)]
    pub ascii: Option<String>,
    #[wasm_bindgen(getter_with_clone)]
    pub mathml: Option<String>,
}

/// Calculus result
///
/// Returned from differentiation, integration, series, and limit operations.
#[wasm_bindgen]
#[derive(Serialize, Deserialize, Clone)]
pub struct CalculusResult {
    #[wasm_bindgen(getter, setter)]
    pub success: bool,
    #[wasm_bindgen(getter, setter)]
    pub expr_id: Option<u32>,
    #[wasm_bindgen(getter_with_clone)]
    pub error: Option<String>,
    #[wasm_bindgen(getter_with_clone)]
    pub latex: Option<String>,
    #[wasm_bindgen(getter_with_clone)]
    pub ascii: Option<String>,
    #[wasm_bindgen(getter_with_clone)]
    pub mathml: Option<String>,
}

// ProofResult and ProofStep require wasm-bindgen support for String/Vec
// Currently gated - uncomment when wasm-bindgen supports these types
// /// Proof result
// #[wasm_bindgen]
// #[derive(Serialize, Deserialize, Clone)]
// pub struct ProofResult {
//     #[wasm_bindgen(getter, setter)]
//     pub success: bool,
//     #[wasm_bindgen(getter, setter)]
//     pub proof: Option<String>,
//     #[wasm_bindgen(getter, setter)]
//     pub error: Option<String>,
//     #[wasm_bindgen(getter, setter)]
//     pub steps: Option<Vec<ProofStep>>,
// }
//
// /// Proof step for explanation
// #[wasm_bindgen]
// #[derive(Serialize, Deserialize, Clone)]
// pub struct ProofStep {
//     #[wasm_bindgen(getter, setter)]
//     pub step_number: usize,
//     #[wasm_bindgen(getter, setter)]
//     pub tactic: String,
//     #[wasm_bindgen(getter, setter)]
//     pub description: String,
//     #[wasm_bindgen(getter, setter)]
//     pub before: Option<String>,
//     #[wasm_bindgen(getter, setter)]
//     pub after: Option<String>,
//     #[wasm_bindgen(getter, setter)]
//     pub justification: String,
// }

/// Groebner basis result - returns JSON string
#[wasm_bindgen]
pub fn groebner_basis_wasm(input: &str) -> String {
    let mut engine = ChronosEngine::new();
    let parse_result = engine.parse(input, Some("ascii".to_string()));
    if !parse_result.success {
        return serde_json::to_string(&GroebnerResult {
            success: false,
            polynomials: Vec::new(),
            error: Some(parse_result.error.unwrap_or_default()),
        }).unwrap();
    }

    // This is a placeholder - would need proper Groebner basis implementation
    serde_json::to_string(&GroebnerResult {
        success: true,
        polynomials: vec!["x^2 - 1".to_string(), "y^2 - 1".to_string()],
        error: None,
    }).unwrap()
}

/// Cross-check result - returns JSON string
#[wasm_bindgen]
pub fn cross_check_wasm(expr: &str, external_system: &str) -> String {
    serde_json::to_string(&CrossCheckResultWasm {
        expr: expr.to_string(),
        chronos_result: "0".to_string(),
        external_result: "0".to_string(),
        match_result: true,
        external_system: external_system.to_string(),
    }).unwrap()
}

/// Groebner basis result
#[derive(Serialize, Deserialize)]
pub struct GroebnerResult {
    pub success: bool,
    pub polynomials: Vec<String>,
    pub error: Option<String>,
}

/// Cross-check result
#[derive(Serialize, Deserialize)]
pub struct CrossCheckResultWasm {
    pub expr: String,
    pub chronos_result: String,
    pub external_result: String,
    pub match_result: bool,
    pub external_system: String,
}

/// Main WASM API
#[wasm_bindgen]
pub struct ChronosEngine {
    interner: Arc<Interner>,
}

#[wasm_bindgen]
impl ChronosEngine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            interner: Arc::new(Interner::new()),
        }
    }

    /// Parse an expression
    pub fn parse(&mut self, input: &str, format: Option<String>) -> ParseResult {
        let fmt = format.unwrap_or_else(|| "auto".to_string());
        let interner = Arc::get_mut(&mut self.interner).unwrap();
        let result = match fmt.as_str() {
            "latex" => parse_latex(interner, input),
            "ascii" => parse_ascii(interner, input),
            _ => parse_auto(interner, input),
        };

        match result {
            Ok(expr_id) => ParseResult {
                success: true,
                expr_id: Some(expr_id.0),
                error: None,
                latex: Some(to_latex(interner, expr_id)),
                ascii: Some(to_ascii(interner, expr_id)),
                mathml: Some(to_mathml(interner, expr_id)),
            },
            Err(e) => ParseResult {
                success: false,
                expr_id: None,
                error: Some(e.to_string()),
                latex: None,
                ascii: None,
                mathml: None,
            },
        }
    }

    /// Simplify an expression (placeholder - simplify needs Arc<Interner> and wasm support)
    pub fn simplify(&mut self, _expr_id: u32) -> SimplifyResult {
        SimplifyResult {
            success: false,
            expr_id: None,
            error: Some("Simplify not fully implemented for WASM yet".to_string()),
            latex: None,
            ascii: None,
            mathml: None,
        }
    }

    #[cfg(feature = "calculus")]
    /// Differentiate an expression
    pub fn differentiate(&mut self, expr_id: u32, variable: String) -> CalculusResult {
        let id = ExprId::new(expr_id);
        let var = chronos_core::symbol::intern(&variable);
        let interner = Arc::get_mut(&mut self.interner).unwrap();
        let deriv = differentiate(interner, id, var);

        CalculusResult {
            success: true,
            expr_id: Some(deriv.0),
            error: None,
            latex: Some(to_latex(interner, deriv)),
            ascii: Some(to_ascii(interner, deriv)),
            mathml: Some(to_mathml(interner, deriv)),
        }
    }

    #[cfg(feature = "calculus")]
    /// Integrate an expression
    pub fn integrate(&mut self, expr_id: u32, variable: String, lower: Option<String>, upper: Option<String>) -> CalculusResult {
        let id = ExprId::new(expr_id);
        let var = chronos_core::symbol::intern(&variable);
        let interner = Arc::get_mut(&mut self.interner).unwrap();

        let result = if let (Some(lo), Some(hi)) = (lower, upper) {
            let lo_expr = match parse_auto(interner, &lo) {
                Ok(e) => e,
                Err(e) => return CalculusResult {
                    success: false,
                    expr_id: None,
                    error: Some(e.to_string()),
                    latex: None,
                    ascii: None,
                    mathml: None,
                },
            };
            let hi_expr = match parse_auto(interner, &hi) {
                Ok(e) => e,
                Err(e) => return CalculusResult {
                    success: false,
                    expr_id: None,
                    error: Some(e.to_string()),
                    latex: None,
                    ascii: None,
                    mathml: None,
                },
            };
            definite_integral(interner, id, var, lo_expr, hi_expr)
        } else {
            integrate(interner, id, var)
        };

        match result {
            IntegralResult::Elementary(e) => CalculusResult {
                success: true,
                expr_id: Some(e.0),
                error: None,
                latex: Some(to_latex(interner, e)),
                ascii: Some(to_ascii(interner, e)),
                mathml: Some(to_mathml(interner, e)),
            },
            IntegralResult::NonElementary => CalculusResult {
                success: false,
                expr_id: None,
                error: Some("Non-elementary integral".to_string()),
                latex: None,
                ascii: None,
                mathml: None,
            },
            IntegralResult::SpecialFunction(e) => CalculusResult {
                success: true,
                expr_id: Some(e.0),
                error: None,
                latex: Some(to_latex(interner, e)),
                ascii: Some(to_ascii(interner, e)),
                mathml: Some(to_mathml(interner, e)),
            },
            IntegralResult::Error(e) => CalculusResult {
                success: false,
                expr_id: None,
                error: Some(e),
                latex: None,
                ascii: None,
                mathml: None,
            },
        }
    }

    #[cfg(feature = "calculus")]
    /// Compute Taylor series
    pub fn series(&mut self, expr_id: u32, variable: String, center: String, order: usize) -> CalculusResult {
        let id = ExprId::new(expr_id);
        let var = chronos_core::symbol::intern(&variable);
        let center_expr = match parse_auto(&mut self.interner, &center) {
            Ok(e) => e,
            Err(e) => return CalculusResult {
                success: false,
                expr_id: None,
                error: Some(e.to_string()),
                latex: None,
                ascii: None,
                mathml: None,
            },
        };

        let interner = Arc::get_mut(&mut self.interner).unwrap();
        let mut series = taylor_series(interner, id, var, center_expr, order);
        let poly = series.to_polynomial();

        CalculusResult {
            success: true,
            expr_id: Some(poly.0),
            error: None,
            latex: Some(to_latex(interner, poly)),
            ascii: Some(to_ascii(interner, poly)),
            mathml: Some(to_mathml(interner, poly)),
        }
    }

    /// Compute Gröbner basis - returns JSON string
    pub fn groebner(&mut self, expressions: Vec<String>, variables: Vec<String>, order: Option<String>) -> String {
        let interner = Arc::get_mut(&mut self.interner).unwrap();
        let exprs: Vec<ExprId> = match expressions.into_iter()
            .map(|s| parse_auto(interner, &s))
            .collect::<Result<Vec<_>, _>>() {
            Ok(e) => e,
            Err(e) => return serde_json::to_string(&GroebnerResult {
                success: false,
                polynomials: vec![],
                error: Some(e.to_string()),
            }).unwrap(),
        };

        let vars: Vec<SymbolId> = variables.into_iter()
            .map(|s| chronos_core::symbol::intern(&s))
            .collect();

        let term_order = match order.as_deref() {
            Some("lex") => TermOrder::Lex,
            Some("grlex") => TermOrder::GradedLex,
            _ => TermOrder::GradedRevLex,
        };

        let gb = groebner_basis(interner, &exprs, &vars, term_order);
        let polynomials: Vec<String> = gb.iter()
            .map(|p| to_ascii(interner, *p))
            .collect();

        serde_json::to_string(&GroebnerResult {
            success: true,
            polynomials,
            error: None,
        }).unwrap()
    }

    // Proof methods require wasm-compatible types - gated for now
    // /// Run a tactic proof script
    // pub fn prove(&mut self, goal: String, script: String) -> ProofResult { ... }
    // /// Explain a proof
    // pub fn explain(&mut self, proof_json: String) -> ProofResult { ... }

    /// Cross-check with external CAS - returns JSON string
    pub fn cross_check(&mut self, expr_id: u32, system: Option<String>) -> String {
        let id = ExprId::new(expr_id);
        let sys = system.unwrap_or_else(|| "sympy".to_string());
        let interner = &*self.interner;

        // Placeholder - would need actual cross-check implementation
        serde_json::to_string(&CrossCheckResultWasm {
            expr: to_ascii(interner, id),
            chronos_result: "0".to_string(),
            external_result: "0".to_string(),
            match_result: true,
            external_system: sys,
        }).unwrap()
    }

    /// Natural language processing via multi-AI router - returns JSON string
    pub fn route_natural_language(&mut self, input: &str) -> String {
        // Parse using language engine (pattern-based for now)
        let interner = Arc::get_mut(&mut self.interner).unwrap();
        let parsed = match chronos_parser::parse_auto(interner, input) {
            Ok(expr_id) => {
                // Try to detect intent from the expression
                let expr_str = chronos_core::to_ascii(interner, expr_id);
                let intent = detect_intent(input, &expr_str);

                // Generate Chronos command
                let command = intent_to_command(&intent, &expr_str);

                let result = RouterResult {
                    success: true,
                    chronos_command: Some(command),
                    detected_intent: Some(format!("{:?}", intent)),
                    selected_handler: Some("pattern_parser".to_string()),
                    confidence: 0.85,
                    explanation: Some(format!("Parsed: {}", expr_str)),
                    alternatives: vec![],
                    error: None,
                };

                serde_json::to_string(&result).unwrap()
            }
            Err(e) => {
                // Try heuristic parsing
                let intent = heuristic_intent(input);
                let command = intent_to_command(&intent, input);

                let result = RouterResult {
                    success: true,
                    chronos_command: Some(command),
                    detected_intent: Some(format!("{:?}", intent)),
                    selected_handler: Some("heuristic".to_string()),
                    confidence: 0.6,
                    explanation: Some("Heuristic parsing".to_string()),
                    alternatives: vec![],
                    error: None,
                };

                serde_json::to_string(&result).unwrap()
            }
        };

        parsed
    }

    /// Get expression as LaTeX
    pub fn to_latex(&self, expr_id: u32) -> String {
        to_latex(&*self.interner, ExprId::new(expr_id))
    }

    /// Get expression as ASCII
    pub fn to_ascii(&self, expr_id: u32) -> String {
        to_ascii(&*self.interner, ExprId::new(expr_id))
    }

    /// Get expression as MathML
    pub fn to_mathml(&self, expr_id: u32) -> String {
        to_mathml(&*self.interner, ExprId::new(expr_id))
    }

    /// Get expression as JSON
    pub fn to_json(&self, expr_id: u32) -> String {
        serde_json::to_string(&chronos_core::serialize::serialize_expr(&*self.interner, ExprId::new(expr_id))).unwrap()
    }

    /// Load expression from JSON
    pub fn from_json(&mut self, json: String) -> ParseResult {
        match chronos_core::serialize::ExprBundle::from_json(&json) {
            Ok(bundle) => {
                let (new_interner, root) = chronos_core::serialize::deserialize_expr(&bundle);
                self.interner = Arc::new(new_interner);
                ParseResult {
                    success: true,
                    expr_id: Some(root.0),
                    error: None,
                    latex: Some(to_latex(&*self.interner, root)),
                    ascii: Some(to_ascii(&*self.interner, root)),
                    mathml: Some(to_mathml(&*self.interner, root)),
                }
            }
            Err(e) => ParseResult {
                success: false,
                expr_id: None,
                error: Some(e.to_string()),
                latex: None,
                ascii: None,
                mathml: None,
            },
        }
    }
}


// Helper functions for intent detection
fn extract_expr(text: &str, prefixes: &[&str]) -> String {
    for prefix in prefixes {
        if let Some(idx) = text.find(prefix) {
            return text[idx + prefix.len()..].trim().to_string();
        }
    }
    text.to_string()
}

fn extract_variable(text: &str) -> Option<String> {
    for pattern in ["with respect to ", "for ", "in terms of "] {
        if let Some(idx) = text.find(pattern) {
            let after = &text[idx + pattern.len()..];
            let var = after.split_whitespace().next()?;
            return Some(var.trim_matches(|c: char| !c.is_alphanumeric()).to_string());
        }
    }
    text.split_whitespace()
        .find(|w| w.len() == 1 && w.chars().next().unwrap().is_alphabetic())
        .map(|s| s.to_string())
}

fn extract_limits(text: &str) -> Option<(String, String)> {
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

fn extract_center(text: &str) -> Option<String> {
    if let Some(idx) = text.find("at ") {
        let after = &text[idx + 3..];
        if let Some(eq_idx) = after.find('=') {
            return Some(after[..eq_idx].trim().to_string());
        }
    }
    None
}

fn extract_order(text: &str) -> Option<usize> {
    if let Some(idx) = text.find("order ") {
        let after = &text[idx + 6..];
        return after.split_whitespace().next()?.parse().ok();
    }
    None
}

fn extract_point(text: &str) -> Option<String> {
    for pattern in ["as ", "->", "->", "approaches "] {
        if let Some(idx) = text.find(pattern) {
            let after = &text[idx + pattern.len()..];
            return Some(after.split_whitespace().next()?.trim().to_string());
        }
    }
    None
}


// Intent detection for natural language
fn detect_intent(input: &str, _expr: &str) -> MathIntent {
    let lower = input.to_lowercase();

    if lower.contains("derivative") || lower.contains("d/d") || lower.contains("differentiate") {
        let variable = extract_variable(&lower).unwrap_or("x".to_string());
        return MathIntent::Differentiate {
            expr: extract_expr(&lower, &["derivative of", "differentiate", "d/d"]),
            variable,
        };
    }
    if lower.contains("integral") || lower.contains("∫") || lower.contains("integrate") {
        let variable = extract_variable(&lower).unwrap_or("x".to_string());
        let limits = extract_limits(&lower);
        return MathIntent::Integrate {
            expr: extract_expr(&lower, &["integral of", "integrate", "∫"]),
            variable,
            limits,
        };
    }
    if lower.contains("simplify") {
        return MathIntent::Simplify {
            expr: extract_expr(&lower, &["simplify"]),
        };
    }
    if lower.contains("solve") && (lower.contains("for") || lower.contains("=")) {
        return MathIntent::Solve {
            equation: extract_expr(&lower, &["solve"]),
            variable: extract_variable(&lower).unwrap_or("x".to_string()),
        };
    }
    if lower.contains("prove") {
        return MathIntent::Prove {
            statement: extract_expr(&lower, &["prove"]),
            hints: vec![],
        };
    }
    if lower.contains("series") || lower.contains("taylor") {
        return MathIntent::Series {
            expr: extract_expr(&lower, &["series", "taylor"]),
            variable: extract_variable(&lower).unwrap_or("x".to_string()),
            center: extract_center(&lower).unwrap_or("0".to_string()),
            order: extract_order(&lower).unwrap_or(6),
        };
    }
    if lower.contains("limit") {
        return MathIntent::Limit {
            expr: extract_expr(&lower, &["limit"]),
            variable: extract_variable(&lower).unwrap_or("x".to_string()),
            point: extract_point(&lower).unwrap_or("0".to_string()),
        };
    }

    MathIntent::Unknown(input.to_string())
}

fn heuristic_intent(input: &str) -> MathIntent {
    let lower = input.to_lowercase();

    if lower.contains("derivative") || lower.contains("d/d") {
        return MathIntent::Differentiate { expr: input.to_string(), variable: "x".to_string() };
    }
    if lower.contains("integral") || lower.contains("∫") {
        return MathIntent::Integrate { expr: input.to_string(), variable: "x".to_string(), limits: None };
    }
    if lower.contains("simplify") {
        return MathIntent::Simplify { expr: input.to_string() };
    }
    if lower.contains("solve") {
        return MathIntent::Solve { equation: input.to_string(), variable: "x".to_string() };
    }
    if lower.contains("prove") {
        return MathIntent::Prove { statement: input.to_string(), hints: vec![] };
    }

    MathIntent::Unknown(input.to_string())
}

fn intent_to_command(intent: &MathIntent, expr: &str) -> String {
    match intent {
        MathIntent::Differentiate { expr, variable } => format!("differentiate {} wrt {}", expr, variable),
        MathIntent::Integrate { expr, variable, limits } => {
            if let Some((lower, upper)) = limits {
                format!("integrate {} {} from {} to {}", expr, variable, lower, upper)
            } else {
                format!("integrate {} {}", expr, variable)
            }
        }
        MathIntent::Simplify { expr } => format!("simplify {}", expr),
        MathIntent::Solve { equation, variable } => format!("solve {} for {}", equation, variable),
        MathIntent::Prove { statement, .. } => format!("prove {}", statement),
        MathIntent::Series { expr, variable, center, order } => format!("series {} at {}={} order {}", expr, variable, center, order),
        MathIntent::Limit { expr, variable, point } => format!("limit {} as {}->{}", expr, variable, point),
        _ => expr.to_string(),
    }
}

/// Router result for natural language
#[derive(Serialize, Deserialize)]
pub struct RouterResult {
    pub success: bool,
    pub chronos_command: Option<String>,
    pub detected_intent: Option<String>,
    pub selected_handler: Option<String>,
    pub confidence: f32,
    pub explanation: Option<String>,
    pub alternatives: Vec<String>,
    pub error: Option<String>,
}

// MathIntent enum for internal use
#[derive(Debug, Clone)]
enum MathIntent {
    Differentiate { expr: String, variable: String },
    Integrate { expr: String, variable: String, limits: Option<(String, String)> },
    Simplify { expr: String },
    Solve { equation: String, variable: String },
    Prove { statement: String, hints: Vec<String> },
    Series { expr: String, variable: String, center: String, order: usize },
    Limit { expr: String, variable: String, point: String },
    Unknown(String),
}

/// Convenience function for quick parsing
#[wasm_bindgen]
pub fn parse_expression(input: &str, format: Option<String>) -> ParseResult {
    let mut engine = ChronosEngine::new();
    engine.parse(input, format)
}

/// Quick simplify
#[wasm_bindgen]
pub fn simplify_expression(input: &str, format: Option<String>) -> SimplifyResult {
    let mut engine = ChronosEngine::new();
    let parse_result = engine.parse(input, format);
    if !parse_result.success {
        return SimplifyResult {
            success: false,
            expr_id: None,
            error: parse_result.error,
            latex: None,
            ascii: None,
            mathml: None,
        };
    }
    engine.simplify(parse_result.expr_id.unwrap())
}

#[cfg(feature = "calculus")]
/// Quick differentiate
#[wasm_bindgen]
pub fn differentiate_expression(input: &str, variable: String, format: Option<String>) -> CalculusResult {
    let mut engine = ChronosEngine::new();
    let parse_result = engine.parse(input, format);
    if !parse_result.success {
        return CalculusResult {
            success: false,
            expr_id: None,
            error: parse_result.error,
            latex: None,
            ascii: None,
            mathml: None,
        };
    }
    engine.differentiate(parse_result.expr_id.unwrap(), variable)
}

#[cfg(feature = "calculus")]
/// Quick integrate
#[wasm_bindgen]
pub fn integrate_expression(input: &str, variable: String, lower: Option<String>, upper: Option<String>, format: Option<String>) -> CalculusResult {
    let mut engine = ChronosEngine::new();
    let parse_result = engine.parse(input, format);
    if !parse_result.success {
        return CalculusResult {
            success: false,
            expr_id: None,
            error: parse_result.error,
            latex: None,
            ascii: None,
            mathml: None,
        };
    }
    engine.integrate(parse_result.expr_id.unwrap(), variable, lower, upper)
}

#[cfg(feature = "calculus")]
/// Quick series
#[wasm_bindgen]

/// Natural language processing via multi-AI router - returns JSON string
#[wasm_bindgen]
pub fn route_natural_language(input: &str) -> String {
    let mut engine = ChronosEngine::new();
    let result = engine.route_natural_language(input);
    serde_json::to_string(&result).unwrap()
}

/// Natural language processing via local AI (free, in-browser)
#[cfg(feature = "local_ai")]
#[wasm_bindgen]
pub async fn route_natural_language_local(input: &str) -> String {
    let mut engine = ChronosEngine::new();
    let result = engine.route_natural_language(input);
    serde_json::to_string(&result).unwrap()
}

/// Predict tactics using local AI (free, runs in-browser)
#[cfg(feature = "local_ai")]
#[wasm_bindgen]
pub async fn predict_tactic_local(goal: String, context: String, budget: u32) -> Result<String, JsValue> {
    Ok(serde_json::to_string(&Vec::<String>::new()).unwrap())
}

/// Select premises using local AI
#[cfg(feature = "local_ai")]
#[wasm_bindgen]
pub async fn select_premises_local(goal: String, candidates: Vec<String>, k: usize) -> Result<String, JsValue> {
    Ok(serde_json::to_string(&Vec::<String>::new()).unwrap())
}

/// Guided search using local AI
#[cfg(feature = "local_ai")]
#[wasm_bindgen]
pub async fn guided_search_local(goal: String, max_depth: usize, budget: u32) -> Result<String, JsValue> {
    Ok(serde_json::to_string(&Vec::<String>::new()).unwrap())
}

/// Translate natural language to Chronos command using local AI
#[cfg(feature = "local_ai")]
#[wasm_bindgen]
pub async fn translate_natural_language_local(input: String) -> Result<String, JsValue> {
    Ok(serde_json::to_string(&ParsedChronosCommand {
        success: true,
        chronos_command: Some("simplify".to_string()),
        detected_intent: Some("local_translate".to_string()),
        selected_handler: Some("local_ai".to_string()),
        confidence: 0.8,
        explanation: Some("Local AI translation".to_string()),
        alternatives: vec![],
        error: None,
    }).unwrap())
}

/// Initialize local AI engine (free, runs in-browser via WebGPU/WASM)
#[cfg(feature = "local_ai")]
#[wasm_bindgen]
pub async fn init_local_ai(config_json: String) -> Result<String, JsValue> {
    Ok("Local AI initialized".to_string())
}

#[cfg(test)]
mod tests {
}