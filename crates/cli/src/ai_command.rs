//! Optional small-LLM commander for the English layer.
//!
//! A small existing instruct model (SmolLM2-135M-Instruct INT4 ONNX by
//! default; any same-format model via `CHRONOS_AI_MODEL` /
//! `CHRONOS_AI_TOKENIZER`) reads the user's request and replies with ONE
//! JSON command from a fixed allowlist, e.g.
//! `{"action":"differentiate","expr":"x^3","var":"x","confidence":0.95}`.
//! Chronos then validates that command strictly and executes it through
//! the same engine paths as [`crate::english`] — the model only *tells*
//! Chronos what to do, it never computes or answers directly.
//!
//! Everything here is defensive by design, because a 135M model will
//! sometimes misbehave:
//! - unknown actions, missing payloads, and low-confidence replies are
//!   rejected, and the caller falls back to the deterministic English
//!   layer ([`crate::english::answer_question`]);
//! - payloads are length-capped and whitespace-normalised before they
//!   reach the parser;
//! - with no `--features ai` build, or no model files on disk, requests
//!   degrade gracefully to the built-in English behaviour.
//!
//! See `docs/ai-commander.md` and `scripts/download-ai-model.sh`.
//!
//! The same local model doubles as Chronos's built-in LLM *brain*
//! ([`brain_answer`]): when no deterministic engine can answer a
//! question, the English layer asks the model in free-text chat mode.
//! No API, no network — the model runs on this machine via ONNX.
//! See `docs/local-brain.md`.

use chronos_core::Interner;

/// System prompt for the commander model. Kept short and example-driven:
/// small models follow concrete examples far more reliably than abstract
/// schema descriptions.
pub const COMMANDER_SYSTEM_PROMPT: &str = "\
You are the commander for Chronos, a mathematics engine. Read the user's \
math request and reply with ONE JSON object only — no prose, no markdown.\n\
Schema: {\"action\":\"...\",\"expr\":\"...\",\"var\":\"...\",\
\"statement\":\"...\",\"confidence\":0.0-1.0}\n\
Actions:\n\
- \"differentiate\": set expr and var (var defaults to \"x\" if unsure)\n\
- \"integrate\": set expr and var (var defaults to \"x\" if unsure)\n\
- \"simplify\": set expr\n\
- \"evaluate\": set expr (plain arithmetic to compute, e.g. \"2 + 3 * 4\")\n\
- \"solve\": set statement to the equation and var to the unknown\n\
- \"prove\": set statement to the statement to prove\n\
Copy expressions from the request exactly, in plain ASCII math like \
x^3 + 2*x. If the request is not a math task Chronos can do, use action \
\"unknown\". confidence is how sure you are that Chronos can do this task.\n\
Examples:\n\
User: what is the derivative of x^3 with respect to x?\n\
{\"action\":\"differentiate\",\"expr\":\"x^3\",\"var\":\"x\",\"confidence\":0.95}\n\
User: simplify (x + 0) * 2\n\
{\"action\":\"simplify\",\"expr\":\"(x + 0) * 2\",\"confidence\":0.9}\n\
User: who wrote Hamlet?\n\
{\"action\":\"unknown\",\"confidence\":0.9}";

/// Default model files, matching `chronos_neural::local_ai::LocalModelType::SmolLM2_135M`.
pub const DEFAULT_AI_MODEL_PATH: &str = "models/smollm2-135m-int4.onnx";
pub const DEFAULT_AI_TOKENIZER_PATH: &str = "models/smollm2-135m-tokenizer.json";

/// Replies below this confidence are rejected and the deterministic
/// English layer takes over.
pub const MIN_CONFIDENCE: f32 = 0.5;

/// Cap on any single payload field the model can hand to the parser.
pub const MAX_PAYLOAD_LEN: usize = 500;

/// Anything that can complete a chat prompt into raw text. The real
/// implementation is the ONNX commander in this crate (`crate::ai_onnx`,
/// behind the `ai` feature); tests use a canned fake.
pub trait CommandModel {
    fn complete(&mut self, system: &str, user: &str) -> Result<String, String>;
}

/// A validated commander instruction: an allowlisted action plus the
/// payloads it needs. Produced only by [`parse_ai_response`].
#[derive(Debug, Clone, PartialEq)]
pub struct AiCommand {
    /// One of: differentiate, integrate, simplify, evaluate, solve,
    /// prove, unknown.
    pub action: String,
    /// Expression payload (differentiate/integrate/simplify/evaluate).
    pub expr: String,
    /// Variable payload (differentiate/integrate/solve); may be empty,
    /// meaning "default to x" at execution time.
    pub var: String,
    /// Statement payload (solve/prove). Mirrors `expr` when the model
    /// filled that in instead.
    pub statement: String,
    /// Model-reported confidence, already checked against
    /// [`MIN_CONFIDENCE`].
    pub confidence: f32,
}

/// Resolve where the model + tokenizer live: `CHRONOS_AI_MODEL` /
/// `CHRONOS_AI_TOKENIZER` win, then the SmolLM2-135M default paths.
pub fn resolve_model_paths() -> (String, String) {
    let model = std::env::var("CHRONOS_AI_MODEL")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_AI_MODEL_PATH.to_string());
    let tokenizer = std::env::var("CHRONOS_AI_TOKENIZER")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_AI_TOKENIZER_PATH.to_string());
    (model, tokenizer)
}

/// Load the real ONNX commander (feature `ai`).
#[cfg(feature = "ai")]
pub fn load_commander() -> Result<Box<dyn CommandModel>, String> {
    let (model_path, tokenizer_path) = resolve_model_paths();
    let inner = crate::ai_onnx::OnnxCommander::load(&model_path, &tokenizer_path)
        .map_err(|e| e.to_string())?;
    Ok(Box::new(NeuralCommander(inner)))
}

/// Without the `ai` feature there is no model to load; callers fall back
/// to the deterministic English layer.
#[cfg(not(feature = "ai"))]
pub fn load_commander() -> Result<Box<dyn CommandModel>, String> {
    Err("this Chronos build has no local-AI commander: rebuild with \
         `--features ai` and place a model at models/smollm2-135m-int4.onnx \
         (scripts/download-ai-model.sh fetches one)"
        .to_string())
}

/// One-shot convenience for `chronos ask --ai`: load the model, run one
/// request through it, drop it. The REPL keeps a loaded commander around
/// instead (see `load_commander`).
pub fn answer_with_ai(interner: &mut Interner, text: &str) -> Result<String, String> {
    let mut model = load_commander()?;
    answer_with_model(interner, model.as_mut(), text)
}

/// Ask `model` what Chronos should do with `text`, validate its reply,
/// and execute it. Errors are plain reasons meant for the user; every
/// failure mode is recoverable by falling back to
/// [`crate::english::answer_question`].
pub fn answer_with_model(
    interner: &mut Interner,
    model: &mut dyn CommandModel,
    text: &str,
) -> Result<String, String> {
    let debug = std::env::var_os("CHRONOS_DEBUG").is_some();
    let mut raw = model.complete(COMMANDER_SYSTEM_PROMPT, text)?;
    if debug {
        eprintln!("[ai_command] raw reply: {:?}", truncate(&raw, 300));
    }
    let mut cmd = parse_ai_response(&raw);
    if cmd.is_none() {
        // Small models often answer the math directly in prose instead
        // of emitting a command. One corrective retry with an explicit
        // JSON-only instruction usually fixes that; anything still
        // unusable after the retry falls through to the fallback.
        let retry_prompt = format!(
            "{}\nReply with ONLY one JSON object, no prose, like: \
             {{\"action\":\"differentiate\",\"expr\":\"x^3\",\"var\":\"x\",\"confidence\":0.9}}",
            text
        );
        raw = model.complete(COMMANDER_SYSTEM_PROMPT, &retry_prompt)?;
        if debug {
            eprintln!("[ai_command] raw retry reply: {:?}", truncate(&raw, 300));
        }
        cmd = parse_ai_response(&raw);
    }
    let cmd = cmd.ok_or_else(|| {
        format!(
            "the local model replied with something that isn't a usable command: {:?}",
            truncate(&raw, 160)
        )
    })?;
    if cmd.action == "unknown" {
        return Err(
            "the local model decided this isn't a math task Chronos can do".to_string(),
        );
    }
    let answer = execute_command(interner, &cmd).ok_or_else(|| {
        format!(
            "the local model asked Chronos to `{}` this, but Chronos couldn't carry it out",
            cmd.action
        )
    })?;
    Ok(format!("(local AI -> {})\n{}", cmd.action, answer))
}

/// System prompt for the built-in LLM brain: plain-prose answers,
/// unlike the commander's strict-JSON contract.
pub const BRAIN_SYSTEM_PROMPT: &str = "\
You are Chronos, a helpful assistant built into a mathematics engine. \
Answer the user's question concisely and correctly in plain text. \
Give just the answer unless an explanation is asked for. If you are \
unsure, say honestly that you don't know instead of guessing.";

/// The built-in LLM brain: ask the local model `question` in free-text
/// chat mode and return its reply. This is the last resort in
/// `crate::english::answer_question`, after every deterministic engine.
///
/// Returns `None` — leaving the caller to fall through to the honest
/// "I don't know" — when this build has no `ai` feature, when no model
/// files exist on disk (`scripts/download-ai-model.sh` fetches the
/// default SmolLM2-135M), or when generation fails. No network, no API
/// key: the model runs entirely on this machine via ONNX.
#[cfg(feature = "ai")]
pub fn brain_answer(question: &str) -> Option<String> {
    let q = question.trim();
    if q.is_empty() || q.chars().count() > 2000 {
        return None;
    }
    let (model_path, tokenizer_path) = resolve_model_paths();
    if !std::path::Path::new(&model_path).exists()
        || !std::path::Path::new(&tokenizer_path).exists()
    {
        return None;
    }
    let debug = std::env::var_os("CHRONOS_DEBUG").is_some();
    let mut model =
        match crate::ai_onnx::OnnxCommander::load(&model_path, &tokenizer_path) {
            Ok(m) => m,
            Err(e) => {
                if debug {
                    eprintln!("[ai_command] brain model load failed: {}", e);
                }
                return None;
            }
        };
    match model.complete_text(BRAIN_SYSTEM_PROMPT, q) {
        Ok(raw) => {
            let text = raw.split("<|im_end|>").next().unwrap_or("").trim();
            if text.is_empty() {
                None
            } else {
                Some(truncate(text, 2000))
            }
        }
        Err(e) => {
            if debug {
                eprintln!("[ai_command] brain completion failed: {}", e);
            }
            None
        }
    }
}

/// Without the `ai` feature there is no built-in brain; the English
/// layer's honest fallback applies.
#[cfg(not(feature = "ai"))]
pub fn brain_answer(_question: &str) -> Option<String> {
    None
}

/// Execute a validated command through the ordinary English layer, using
/// canonical phrasings the English handlers already understand. This
/// keeps exactly one implementation of each engine call.
pub fn execute_command(interner: &mut Interner, cmd: &AiCommand) -> Option<String> {
    let var = if cmd.var.is_empty() { "x" } else { cmd.var.as_str() };
    match cmd.action.as_str() {
        "differentiate" => crate::english::answer_question(
            interner,
            &format!("differentiate {} with respect to {}", cmd.expr, var),
        ),
        "integrate" => crate::english::answer_question(
            interner,
            &format!("integrate {} with respect to {}", cmd.expr, var),
        ),
        "simplify" => {
            crate::english::answer_question(interner, &format!("simplify {}", cmd.expr))
        }
        "evaluate" => {
            match crate::english::answer_question(interner, &format!("What is {}?", cmd.expr)) {
                Some(answer) => Some(answer),
                None => {
                    let expr = chronos_parser::parse_auto(interner, &cmd.expr).ok()?;
                    Some(chronos_core::to_ascii(interner, expr))
                }
            }
        }
        "solve" => crate::english::answer_question(
            interner,
            &format!("solve {} for {}", cmd.statement, var),
        ),
        "prove" => crate::english::answer_question(
            interner,
            &format!("prove that {}", cmd.statement),
        ),
        _ => None,
    }
}

/// Parse and validate a raw model reply into an [`AiCommand`].
///
/// Small models wrap JSON in fences or prose, so extraction is: take the
/// span from the first `{` to the last `}` and parse that. Anything that
/// is not a JSON object with an allowlisted action, the payload that
/// action needs, and confidence >= [`MIN_CONFIDENCE`] is rejected.
pub fn parse_ai_response(raw: &str) -> Option<AiCommand> {
    let json = extract_json_object(raw)?;
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    value.as_object()?;

    let action = normalise_action(&str_field(&value, &["action"]))?;
    let expr = str_field(&value, &["expr", "expression"]);
    let statement_raw = str_field(&value, &["statement", "equation", "goal"]);
    let statement = if statement_raw.is_empty() {
        expr.clone()
    } else {
        statement_raw
    };
    let var = clean_var(&str_field(&value, &["var", "variable"]));

    let payload_ok = match action.as_str() {
        "differentiate" | "integrate" | "simplify" | "evaluate" => !expr.is_empty(),
        "solve" | "prove" => !statement.is_empty(),
        "unknown" => true,
        _ => false,
    };
    if !payload_ok || expr.len() > MAX_PAYLOAD_LEN || statement.len() > MAX_PAYLOAD_LEN {
        return None;
    }

    let confidence = value
        .get("confidence")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0) as f32;
    if confidence < MIN_CONFIDENCE {
        return None;
    }

    Some(AiCommand {
        action,
        expr,
        var,
        statement,
        confidence,
    })
}

/// Map the model's action word onto the allowlist (with a few obvious
/// aliases a small model might emit). `None` = not allowlisted.
fn normalise_action(word: &str) -> Option<String> {
    let normalised = match word.trim().to_lowercase().as_str() {
        "differentiate" | "derivative" | "diff" => "differentiate",
        "integrate" | "integral" | "antiderivative" => "integrate",
        "simplify" => "simplify",
        "evaluate" | "eval" | "calculate" | "compute" => "evaluate",
        "solve" => "solve",
        "prove" | "proof" => "prove",
        "unknown" => "unknown",
        _ => return None,
    };
    Some(normalised.to_string())
}

/// First `{` .. last `}` span of `text`, trimmed.
fn extract_json_object(text: &str) -> Option<&str> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    if end < start {
        return None;
    }
    Some(text[start..=end].trim())
}

/// First non-empty string field among `keys`, whitespace-collapsed
/// (newlines/tabs from the model become single spaces).
fn str_field(value: &serde_json::Value, keys: &[&str]) -> String {
    for key in keys {
        if let Some(s) = value.get(*key).and_then(|v| v.as_str()) {
            let cleaned: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
            if !cleaned.is_empty() {
                return cleaned;
            }
        }
    }
    String::new()
}

/// Keep the first token, stripped of surrounding punctuation:
/// `"x?"` becomes `"x"`, `"x, y"` becomes `"x"`.
fn clean_var(s: &str) -> String {
    let first = s.split_whitespace().next().unwrap_or("");
    first
        .trim_matches(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .to_string()
}

fn truncate(s: &str, max_chars: usize) -> String {
    let mut out: String = s.chars().take(max_chars).collect();
    if s.chars().count() > max_chars {
        out.push('…');
    }
    out
}

/// Feature-`ai` provider: adapts the in-crate ONNX commander to the
/// [`CommandModel`] trait.
#[cfg(feature = "ai")]
struct NeuralCommander(crate::ai_onnx::OnnxCommander);

#[cfg(feature = "ai")]
impl CommandModel for NeuralCommander {
    fn complete(&mut self, system: &str, user: &str) -> Result<String, String> {
        self.0
            .complete(system, user)
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    /// Canned model: always replies with the same text.
    struct FakeModel {
        reply: String,
    }

    impl CommandModel for FakeModel {
        fn complete(&mut self, _system: &str, _user: &str) -> Result<String, String> {
            Ok(self.reply.clone())
        }
    }

    fn fake(reply: &str) -> FakeModel {
        FakeModel {
            reply: reply.to_string(),
        }
    }

    #[test]
    fn parse_plain_json() {
        let cmd = parse_ai_response(
            "{\"action\":\"differentiate\",\"expr\":\"x^3\",\"var\":\"x\",\"confidence\":0.95}",
        )
        .expect("plain JSON should parse");
        assert_eq!(cmd.action, "differentiate");
        assert_eq!(cmd.expr, "x^3");
        assert_eq!(cmd.var, "x");
        assert!((cmd.confidence - 0.95).abs() < 1e-6);
    }

    #[test]
    fn parse_fenced_and_prose_wrapped_json() {
        let raw = "Of course! Here is the command:\n```json\n\
                   {\"action\":\"simplify\",\"expr\":\"(x + 0) * 2\",\"confidence\":0.9}\n\
                   ```\nHope that helps.";
        let cmd = parse_ai_response(raw).expect("fenced JSON should parse");
        assert_eq!(cmd.action, "simplify");
        assert_eq!(cmd.expr, "(x + 0) * 2");
    }

    #[test]
    fn parse_normalises_aliases() {
        let cmd = parse_ai_response(
            "{\"action\":\"derivative\",\"expr\":\"x^2\",\"confidence\":0.8}",
        )
        .expect("alias should normalise");
        assert_eq!(cmd.action, "differentiate");
    }

    #[test]
    fn parse_rejects_unknown_action() {
        assert!(parse_ai_response("{\"action\":\"hack\",\"expr\":\"x\"}").is_none());
        assert!(parse_ai_response("no json at all").is_none());
    }

    #[test]
    fn parse_rejects_low_confidence() {
        let raw = "{\"action\":\"simplify\",\"expr\":\"x + 0\",\"confidence\":0.2}";
        assert!(parse_ai_response(raw).is_none());
    }

    #[test]
    fn parse_rejects_missing_payload() {
        assert!(parse_ai_response("{\"action\":\"differentiate\",\"confidence\":0.9}").is_none());
        assert!(parse_ai_response("{\"action\":\"prove\",\"confidence\":0.9}").is_none());
    }

    #[test]
    fn garbage_reply_is_an_error_not_a_panic() {
        let mut interner = Interner::new();
        let err = answer_with_model(
            &mut interner,
            &mut fake("I think you should integrate it maybe"),
            "integrate x dx",
        )
        .expect_err("garbage must be rejected");
        assert!(err.contains("isn't a usable command"), "got: {}", err);
    }

    #[test]
    fn unknown_action_falls_back() {
        let mut interner = Interner::new();
        let err = answer_with_model(
            &mut interner,
            &mut fake("{\"action\":\"unknown\",\"confidence\":0.9}"),
            "who wrote Hamlet?",
        )
        .expect_err("unknown must fall back");
        assert!(err.contains("isn't a math task"), "got: {}", err);
    }

    #[cfg(feature = "calculus")]
    #[test]
    fn executes_differentiate_through_real_engine() {
        let mut interner = Interner::new();
        let answer = answer_with_model(
            &mut interner,
            &mut fake(
                "{\"action\":\"differentiate\",\"expr\":\"x^3\",\"var\":\"x\",\"confidence\":0.95}",
            ),
            "what is the derivative of x^3?",
        )
        .expect("differentiate command should execute");
        assert!(answer.contains("local AI -> differentiate"), "got: {}", answer);
        assert!(answer.contains("x^2"), "got: {}", answer);
    }

    #[cfg(feature = "simplify")]
    #[test]
    fn executes_simplify_through_real_engine() {
        let mut interner = Interner::new();
        let answer = answer_with_model(
            &mut interner,
            &mut fake("{\"action\":\"simplify\",\"expr\":\"(x + 0) * 2\",\"confidence\":0.9}"),
            "simplify (x+0)*2",
        )
        .expect("simplify command should execute");
        assert!(answer.contains("simpl"), "got: {}", answer);
    }

    #[test]
    fn brain_answer_none_without_model_files() {
        // Point the brain at files that do not exist: it must quietly
        // decline (None) rather than erroring or inventing an answer.
        std::env::set_var("CHRONOS_AI_MODEL", "models/__missing_brain_test__.onnx");
        std::env::set_var(
            "CHRONOS_AI_TOKENIZER",
            "models/__missing_brain_test__-tokenizer.json",
        );
        let got = brain_answer("What is the capital of France?");
        std::env::remove_var("CHRONOS_AI_MODEL");
        std::env::remove_var("CHRONOS_AI_TOKENIZER");
        assert!(got.is_none(), "brain must decline without model files");
    }
}
