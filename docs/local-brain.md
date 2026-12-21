# Chronos built-in LLM brain (local model, no API)

Chronos has a brain of its own: a small large-language-model that runs
**entirely on your machine** via ONNX — no API key, no account, no
network. It is the same local model Chronos uses for the optional
`--ai` math-command commander (`docs/ai-commander.md`), used in a
different mode: free-text chat instead of strict JSON commands.

## How it fits together

`crate::english::answer_question` tries, in order:

1. the deterministic engines (symbolic math, word-problem solvers,
   knowledge base, word arithmetic) — always first, always exact;
2. **the built-in LLM brain** (`ai_command::brain_answer`) — only for
   questions none of the engines could answer;
3. the honest "I don't know" fallback — if no local model is present.

So math keeps its step-by-step, verifiable answers, and the LLM only
fills the gaps (general knowledge, explanations, chit-chat).

## Setup

```sh
# 1. Build with the local-AI feature (needs a C/C++ toolchain + clang).
cargo build -p chronos-cli --features ai

# 2. Download the default model once (~1 GB, Qwen2.5-1.5B-Instruct INT4 ONNX).
scripts/download-ai-model.sh

# 3. Just ask — in the REPL or one-shot:
cargo run -p chronos-cli --features ai -- ask -q "Why is the sky blue?"
```

With no model files on disk the brain simply stays asleep and
Chronos behaves exactly like a stock build.

## Choosing your brain

The default download is **Qwen2.5-1.5B-Instruct** (INT4, ~1 GB) — a
proper little LLM that answers general questions quite well on CPU.
Prefer lighter/faster? SmolLM2-135M-Instruct (~80 MB) still routes
math requests well but is a much weaker general brain. Want more
quality? Qwen2.5-3B-Instruct ONNX exports work too. Any INT4 ONNX
chat export with `input_ids`/`attention_mask` inputs and a `logits`
output is compatible. Point Chronos at your files with:

```sh
export CHRONOS_AI_MODEL=/path/to/model_quantized.onnx
export CHRONOS_AI_TOKENIZER=/path/to/tokenizer.json
```

(`scripts/download-ai-model.sh` documents repo/file overrides for the
downloader.)

## Notes

- Generation is greedy and capped (256 new tokens for prose answers).
- Non-default models may need `CHRONOS_AI_KV_HEADS` / `CHRONOS_AI_HEAD_DIM`
  (the defaults match Qwen2.5-1.5B: 2 KV heads × 128 head-dim).
- The model answers in plain text; output is trimmed, cut at the chat
  end-of-turn marker, and capped at 2000 characters.
- Set `CHRONOS_DEBUG=1` for `[ai_command]` diagnostics on stderr.
- The model is loaded fresh for each brain answer (a deliberate
  simplicity-over-latency choice); questions the engines answer
  directly never touch it.
