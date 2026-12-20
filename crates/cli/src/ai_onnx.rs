//! Native ONNX commander: a small existing instruct model run locally.
//!
//! Loads an INT4 ONNX chat model (SmolLM2-135M-Instruct by default — see
//! `scripts/download-ai-model.sh`) together with its `tokenizer.json`,
//! formats a ChatML prompt, and generates greedily, token by token,
//! until EOS, a complete JSON object, or `MAX_NEW_TOKENS`.
//!
//! Scope notes, honestly:
//! - Generation recomputes the full sequence at every step (no KV
//!   cache): O(n^2) forwards, fine at 135M scale for a ~100-token JSON
//!   reply, and it works with plain ONNX exports whose only inputs are
//!   `input_ids` + `attention_mask` and whose output is `logits`.
//! - Exports that *require* `past_key_values` inputs will fail to run;
//!   callers (`chronos-cli`'s `ai_command`) treat any failure here as
//!   "model unavailable" and fall back to deterministic English.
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

/// Candidate end-of-stream token strings, looked up in the tokenizer
/// added-token vocabulary. SmolLM2/Qwen ChatML models end turns with
/// `<|im_end|>`; older exports use `<|end_of_text|>` or `</s>`.
const EOS_CANDIDATES: [&str; 4] = ["<|im_end|>", "<|end_of_text|>", "</s>", "<eos>"];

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

/// A loaded small instruct model ready to complete chat prompts.
pub struct OnnxCommander {
    session: ort::session::Session,
    tokenizer: tokenizers::Tokenizer,
    eos_token_ids: Vec<i64>,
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
        })
    }

    /// Complete one chat turn: `system` + `user` in, raw model text out.
    /// Greedy decoding (argmax) on purpose — for command emission we
    /// want the most likely JSON, not creativity.
    pub fn complete(
        &mut self,
        system: &str,
        user: &str,
    ) -> Result<String, CommanderError> {
        let prompt = format!(
            "<|im_start|>system\n{}<|im_end|>\n<|im_start|>user\n{}<|im_end|>\n<|im_start|>assistant\n",
            system, user
        );

        let encoding = self
            .tokenizer
            .encode(prompt.as_str(), true)
            .map_err(|e| CommanderError::TokenizerError(e.to_string()))?;
        let mut input_ids: Vec<i64> = encoding
            .get_ids()
            .iter()
            .map(|&id| id as i64)
            .collect();
        let prompt_len = input_ids.len();

        for _ in 0..MAX_NEW_TOKENS {
            let seq_len = input_ids.len();
            // ort rc15 from_array takes (shape, owned data).
            let shape = [1usize, seq_len];
            let attention_mask: Vec<i64> = vec![1; seq_len];

            let input_ids_tensor =
                ort::value::Tensor::from_array((shape, input_ids.clone()))
                    .map_err(|e| CommanderError::InferenceFailed(e.to_string()))?;
            let attention_mask_tensor =
                ort::value::Tensor::from_array((shape, attention_mask))
                    .map_err(|e| CommanderError::InferenceFailed(e.to_string()))?;
            // The SmolLM2 ONNX export requires position_ids (rotary
            // embeddings); without it the graph fails at runtime with
            // "Missing Input: position_ids".
            let position_ids: Vec<i64> = (0..seq_len as i64).collect();
            let position_ids_tensor =
                ort::value::Tensor::from_array((shape, position_ids))
                    .map_err(|e| CommanderError::InferenceFailed(e.to_string()))?;

            let inputs = ort::inputs![
                "input_ids" => input_ids_tensor,
                "attention_mask" => attention_mask_tensor,
                "position_ids" => position_ids_tensor
            ];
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
            let last_logits =
                &all_logits[(seq_len - 1) * vocab_size..][..vocab_size];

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
            input_ids.push(next_id);

            // Early stop: once a complete JSON object has been emitted
            // there is nothing more we want from a commander model.
            let generated_ids: Vec<u32> = input_ids[prompt_len..]
                .iter()
                .map(|&id| id as u32)
                .collect();
            if let Ok(text) = self.tokenizer.decode(&generated_ids, true) {
                let trimmed = text.trim();
                if trimmed.contains('{') && trimmed.ends_with('}') {
                    break;
                }
            }
        }

        let generated_ids: Vec<u32> = input_ids[prompt_len..]
            .iter()
            .map(|&id| id as u32)
            .collect();
        self.tokenizer
            .decode(&generated_ids, true)
            .map_err(|e| CommanderError::TokenizerError(e.to_string()))
    }
}
