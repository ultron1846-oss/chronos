//! Native ONNX commander: a small existing instruct model run locally.
//!
//! Loads an INT4 ONNX chat model (Qwen2.5-1.5B-Instruct by default — see
//! `scripts/download-ai-model.sh`) together with its `tokenizer.json`,
//! formats a ChatML prompt, and generates greedily, token by token,
//! until EOS, a complete JSON object, or `MAX_NEW_TOKENS`.
//!
//! Two generation modes, chosen from the session's declared inputs:
//! - **KV-cache mode** (transformers.js-style exports): the graph
//!   declares `past_key_values.{i}.key/.value` inputs and returns
//!   `present.{i}.key/.value` outputs. Prefill runs the whole prompt
//!   with empty past tensors; subsequent steps feed back the cached
//!   presents with a single new token.
//! - **Full-sequence mode**: no past inputs declared; the whole
//!   sequence is re-fed every step (slower, but works for plain
//!   exports). `position_ids` is fed only if the graph declares it.
//!
//! Scope notes, honestly:
//! - Exports that *require* `past_key_values` inputs are supported via
//!   KV mode above; the empty-past shape's kv-heads/head-dim come from
//!   Qwen2.5-1.5B defaults (2 × 128), overridable with
//!   `CHRONOS_AI_KV_HEADS` / `CHRONOS_AI_HEAD_DIM` for other models
//!   (layer count is read from the graph's input names).
//! - Lives in the CLI crate (feature `ai`) rather than
//!   `chronos-neural`: the neural crate predates the `ort` 2.0-rc15
//!   API and does not compile yet, and the commander must not be held
//!   hostage to it. Building it needs a native ONNX Runtime toolchain
//!   (clang et al.).

use thiserror::Error;

/// Hard cap on generated tokens. A commander JSON object is well under
/// 96 tokens; the cap exists so a rambling small model cannot spin
/// forever on CPU.
const MAX_NEW_TOKENS: usize = 96;

/// Token cap for free-text brain answers (prose needs more room than
/// one-line JSON commands).
const BRAIN_MAX_NEW_TOKENS: usize = 256;

/// Candidate end-of-stream token strings, looked up in the tokenizer
/// added-token vocabulary. SmolLM2/Qwen ChatML models end turns with
/// `<|im_end|>`; older exports use `<|end_of_text|>` or `</s>`.
const EOS_CANDIDATES: [&str; 4] = ["<|im_end|>", "<|end_of_text|>", "</s>", "<eos>"];

/// Qwen2.5-1.5B defaults for empty KV-cache tensor shapes
/// (num_key_value_heads = 2, head_dim = 128).
const DEFAULT_KV_HEADS: usize = 2;
const DEFAULT_HEAD_DIM: usize = 128;

#[derive(Debug, Error)]
pub enum CommanderError {
    #[error("model loading failed: {0}")]
    ModelLoadingFailed(String),
    #[error("tokenizer loading failed: {0}")]
    TokenizerLoadingFailed(String),
    #[error("inference failed: {0}")]
    InferenceFailed(String),
    #[error("tokenizer error: {0}")]
    TokenizerError(String),
    #[error(
        "model file not found: {0} (fetch one with scripts/download-ai-model.sh, \
         or point CHRONOS_AI_MODEL / CHRONOS_AI_TOKENIZER at your own files)"
    )]
    ModelFileMissing(String),
}

/// One cached key/value tensor (shape + flattened f32 data), cloned out
/// of a step's outputs so it can be fed back as the next step's past.
#[derive(Clone)]
struct CachedTensor {
    dims: Vec<usize>,
    data: Vec<f32>,
}

fn i64_tensor(
    dims: &[usize],
    data: Vec<i64>,
) -> Result<ort::value::Tensor<i64>, CommanderError> {
    ort::value::Tensor::from_array((dims, data))
        .map_err(|e| CommanderError::InferenceFailed(e.to_string()))
}

fn f32_tensor(
    dims: &[usize],
    data: Vec<f32>,
) -> Result<ort::value::Tensor<f32>, CommanderError> {
    ort::value::Tensor::from_array((dims, data))
        .map_err(|e| CommanderError::InferenceFailed(e.to_string()))
}

/// A loaded small instruct model ready to complete chat prompts.
pub struct OnnxCommander {
    session: ort::session::Session,
    tokenizer: tokenizers::Tokenizer,
    eos_token_ids: Vec<i64>,
    /// Declared graph input names (drives KV/position_ids handling).
    input_names: Vec<String>,
    /// Number of transformer layers if the graph uses a KV cache,
    /// else 0 (full-sequence mode).
    num_layers: usize,
    kv_heads: usize,
    head_dim: usize,
}

impl OnnxCommander {
    /// Load the ONNX model + tokenizer from disk.
    pub fn load(model_path: &str, tokenizer_path: &str) -> Result<Self, CommanderError> {
        if !std::path::Path::new(model_path).exists() {
            return Err(CommanderError::ModelFileMissing(model_path.to_string()));
        }
        if !std::path::Path::new(tokenizer_path).exists() {
            return Err(CommanderError::ModelFileMissing(tokenizer_path.to_string()));
        }

        let tokenizer = tokenizers::Tokenizer::from_file(tokenizer_path)
            .map_err(|e| CommanderError::TokenizerLoadingFailed(e.to_string()))?;

        // ort 2.0-rc15: the session builder takes an &Environment and
        // the terminal builder method is commit_from_file. Session
        // owns what it needs in rc15 (no lifetime parameter), so the
        // environment can be a plain local.
        let environment = ort::init()
            .build()
            .map_err(|e| CommanderError::ModelLoadingFailed(e.to_string()))?;
        let session = ort::session::Session::builder(&environment)
            .map_err(|e| CommanderError::ModelLoadingFailed(e.to_string()))?
            .commit_from_file(model_path)
            .map_err(|e| CommanderError::ModelLoadingFailed(e.to_string()))?;

        // Discover KV-cache inputs, if any: past_key_values.{i}.key
        let input_names: Vec<String> = session
            .inputs()
            .iter()
            .map(|input| input.name().to_string())
            .collect();
        let num_layers = input_names
            .iter()
            .filter_map(|name| name.strip_prefix("past_key_values."))
            .filter_map(|rest| rest.strip_suffix(".key"))
            .filter_map(|idx| idx.parse::<usize>().ok())
            .max()
            .map(|max| max + 1)
            .unwrap_or(0);

        let kv_heads = std::env::var("CHRONOS_AI_KV_HEADS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(DEFAULT_KV_HEADS);
        let head_dim = std::env::var("CHRONOS_AI_HEAD_DIM")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(DEFAULT_HEAD_DIM);

        // Collect whichever EOS spellings this tokenizer actually has.
        // If none match, generation simply relies on the JSON-complete
        // check and the token cap below.
        let vocab = tokenizer.get_vocab(true);
        let eos_token_ids: Vec<i64> = EOS_CANDIDATES
            .iter()
            .filter_map(|name| vocab.get(*name).map(|id| *id as i64))
            .collect();

        Ok(Self {
            session,
            tokenizer,
            eos_token_ids,
            input_names,
            num_layers,
            kv_heads,
            head_dim,
        })
    }

    fn has_input(&self, name: &str) -> bool {
        self.input_names.iter().any(|n| n == name)
    }

    /// Complete one chat turn: `system` + `user` in, raw model text out.
    /// Greedy decoding (argmax) on purpose — for command emission we
    /// want the most likely JSON, not creativity.
    pub fn complete(&mut self, system: &str, user: &str) -> Result<String, CommanderError> {
        let prompt = format!(
            "<|im_start|>system\n{}<|im_end|>\n<|im_start|>user\n{}<|im_end|>\n<|im_start|>assistant\n{{",
            system, user
        );
        self.generate(&prompt, MAX_NEW_TOKENS, true)
    }

    /// Free-text chat completion without the commander's forced `{`
    /// prefix and JSON early-stop: the model answers in plain prose.
    /// Used by the built-in LLM brain (`crate::ai_command::brain_answer`).
    pub fn complete_text(&mut self, system: &str, user: &str) -> Result<String, CommanderError> {
        let prompt = format!(
            "<|im_start|>system\n{}<|im_end|>\n<|im_start|>user\n{}<|im_end|>\n<|im_start|>assistant\n",
            system, user
        );
        self.generate(&prompt, BRAIN_MAX_NEW_TOKENS, false)
    }

    fn generate(
        &mut self,
        prompt: &str,
        max_new_tokens: usize,
        stop_on_json: bool,
    ) -> Result<String, CommanderError> {
        let encoding = self
            .tokenizer
            .encode(prompt, true)
            .map_err(|e| CommanderError::TokenizerError(e.to_string()))?;
        let prompt_ids: Vec<i64> = encoding.get_ids().iter().map(|&id| id as i64).collect();

        let kv_mode = self.num_layers > 0;
        let wants_position_ids = self.has_input("position_ids");

        // KV-cache state: per layer, the last step's present key/value.
        let mut past: Vec<Option<(CachedTensor, CachedTensor)>> =
            vec![None; self.num_layers];
        // Full-sequence mode working set (unused in KV mode).
        let mut sequence: Vec<i64> = prompt_ids.clone();
        // KV mode: ids fed at the current step (whole prompt first).
        let mut step_ids: Vec<i64> = prompt_ids.clone();
        // Tokens already in the KV cache (= position offset of step_ids).
        let mut past_len: usize = 0;
        let mut generated_ids: Vec<u32> = Vec::new();

        for _ in 0..max_new_tokens {
            let feed_ids: Vec<i64> = if kv_mode {
                step_ids.clone()
            } else {
                sequence.clone()
            };
            let seq_len = feed_ids.len();
            let total_len = if kv_mode {
                past_len + seq_len
            } else {
                seq_len
            };
            let position_offset = if kv_mode { past_len } else { 0 };

            // Element type inferred from inputs! (its SessionInputValue
            // type lives at a path we needn't name); dynamic entries
            // (position_ids / past_key_values) are pushed below.
            let mut inputs = ort::inputs![
                "input_ids" => i64_tensor(&[1, seq_len], feed_ids)?,
                "attention_mask" => i64_tensor(&[1, total_len], vec![1; total_len])?
            ];
            if wants_position_ids {
                let position_ids: Vec<i64> =
                    (position_offset..position_offset + seq_len)
                        .map(|p| p as i64)
                        .collect();
                inputs.push((
                    "position_ids".into(),
                    i64_tensor(&[1, seq_len], position_ids)?.into(),
                ));
            }
            if kv_mode {
                for layer in 0..self.num_layers {
                    let (key, value) = match &past[layer] {
                        Some(pair) => pair.clone(),
                        None => {
                            let empty_dims = [1, self.kv_heads, 0, self.head_dim];
                            (
                                CachedTensor {
                                    dims: empty_dims.to_vec(),
                                    data: Vec::new(),
                                },
                                CachedTensor {
                                    dims: empty_dims.to_vec(),
                                    data: Vec::new(),
                                },
                            )
                        }
                    };
                    inputs.push((
                        format!("past_key_values.{}.key", layer).into(),
                        f32_tensor(&key.dims, key.data)?.into(),
                    ));
                    inputs.push((
                        format!("past_key_values.{}.value", layer).into(),
                        f32_tensor(&value.dims, value.data)?.into(),
                    ));
                }
            }

            let outputs = self
                .session
                .run(inputs)
                .map_err(|e| CommanderError::InferenceFailed(e.to_string()))?;

            let first_output = outputs.values().next();
            let logits = outputs
                .get("logits")
                .or_else(|| first_output.as_deref())
                .ok_or_else(|| {
                    CommanderError::InferenceFailed("no output tensor found".to_string())
                })?;
            // ort rc15: try_extract_tensor returns (&Shape, &[f32]).
            let (logits_shape, all_logits) = logits
                .try_extract_tensor::<f32>()
                .map_err(|e| CommanderError::InferenceFailed(e.to_string()))?;

            if logits_shape.len() < 3 {
                return Err(CommanderError::InferenceFailed(format!(
                    "unexpected logits shape {:?}",
                    logits_shape
                )));
            }
            let vocab_size = logits_shape[2] as usize;
            let last_logits = &all_logits[(seq_len - 1) * vocab_size..][..vocab_size];

            // Greedy: argmax over the final position's logits.
            let mut next_id: i64 = 0;
            let mut best = f32::NEG_INFINITY;
            for (idx, &logit) in last_logits.iter().enumerate() {
                if logit > best {
                    best = logit;
                    next_id = idx as i64;
                }
            }

            if self.eos_token_ids.contains(&next_id) {
                break;
            }
            generated_ids.push(next_id as u32);

            if kv_mode {
                // Cache this step's presents for the next step.
                for layer in 0..self.num_layers {
                    let key = extract_cached(&outputs, layer, "key")?;
                    let value = extract_cached(&outputs, layer, "value")?;
                    past[layer] = Some((key, value));
                }
                past_len = total_len;
                step_ids = vec![next_id];
            } else {
                sequence.push(next_id);
            }

            // Early stop (commander mode only): once a complete JSON
            // object has been emitted there is nothing more we want.
            // Free-text brain answers must not stop at a stray `}`.
            if stop_on_json {
                if let Ok(text) = self.tokenizer.decode(&generated_ids, true) {
                    let combined = format!("{{{}", text);
                    let trimmed = combined.trim();
                    if trimmed.contains('{') && trimmed.ends_with('}') {
                        break;
                    }
                }
            }
        }

        let decoded = self
            .tokenizer
            .decode(&generated_ids, true)
            .map_err(|e| CommanderError::TokenizerError(e.to_string()))?;
        // The prompt primes the reply with "{" (see the prompt format
        // above); put it back so the reply is the complete JSON object.
        Ok(format!("{{{}", decoded))
    }
}

/// Clone one `present.{layer}.{kind}` (or `past_key_values.{layer}.{kind}`)
/// output tensor out of a finished step.
fn extract_cached(
    outputs: &ort::session::SessionOutputs,
    layer: usize,
    kind: &str,
) -> Result<CachedTensor, CommanderError> {
    let present_name = format!("present.{}.{}", layer, kind);
    let past_name = format!("past_key_values.{}.{}", layer, kind);
    let value = outputs
        .get(&present_name)
        .or_else(|| outputs.get(&past_name))
        .ok_or_else(|| {
            CommanderError::InferenceFailed(format!(
                "missing KV output {} (also tried {})",
                present_name, past_name
            ))
        })?;
    let (shape, data) = value
        .try_extract_tensor::<f32>()
        .map_err(|e| CommanderError::InferenceFailed(e.to_string()))?;
    Ok(CachedTensor {
        dims: shape.iter().map(|&d| d as usize).collect(),
        data: data.to_vec(),
    })
}
