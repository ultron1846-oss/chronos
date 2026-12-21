# Local AI commander (optional)

Chronos can optionally let a **small existing AI model** tell it what to do.
The model never produces answers itself — it only translates your request
into one validated JSON command, and Chronos executes that command with its
normal math engines (the same code paths as `crates/cli/src/english.rs`).

```
you ──► small ONNX model ──► {"action":"differentiate","expr":"x^3","var":"x"}
                                   │
                                   ▼  validated against an allowlist
                            Chronos executes ──► "The derivative of x^3 … is 3 * x^2."
```

## The model

Default: **Qwen2.5-1.5B-Instruct**, INT4 ONNX, ~1 GB
(Hugging Face: `Qwen/Qwen2.5-1.5B-Instruct`; the script below
fetches the `onnx-community` ONNX mirror for the weights and the
upstream repo's `tokenizer.json`, whose format the `tokenizers` crate
accepts).

Any compatible INT4 ONNX chat export works — inputs `input_ids` +
`attention_mask`, output `logits` — e.g. SmolLM2-135M-Instruct ONNX
(~80 MB; very fast, weaker at following the JSON format) or
Qwen2.5-3B-Instruct for more quality. Point Chronos at your files with
the env vars below.

## Getting it

```bash
scripts/download-ai-model.sh   # → models/qwen2.5-1.5b-int4.onnx + tokenizer
cargo build -p chronos-cli --features ai
```

The `ai` feature pulls in `ort` + `tokenizers` directly (the runner
lives in `crates/cli/src/ai_onnx.rs`), so building it needs a native
ONNX Runtime toolchain (clang etc.). Nothing changes in the default
build. Note the runner deliberately does *not* live in
`chronos-neural`: that crate predates the `ort` 2.0-rc15 API and does
not compile yet, and the commander must not be held hostage to it.

## Using it

```bash
chronos ask --ai "what is the derivative of x^3 with respect to x?"
chronos repl    # then:  :ai integrate sin(x) dx
```

| Env var | Purpose | Default |
| --- | --- | --- |
| `CHRONOS_AI_MODEL` | Path to the `.onnx` model | `models/qwen2.5-1.5b-int4.onnx` |
| `CHRONOS_AI_TOKENIZER` | Path to `tokenizer.json` | `models/qwen2.5-1.5b-tokenizer.json` |

Paths are relative to the directory you run `chronos` from.

## What the model may ask for

Exactly these actions (anything else is rejected):

| Action | Payload |
| --- | --- |
| `differentiate` | `expr`, `var` |
| `integrate` | `expr`, `var` |
| `simplify` | `expr` |
| `evaluate` | `expr` |
| `solve` | `statement` (equation), `var` |
| `prove` | `statement` |
| `unknown` | — (model says "not a math task") |

Replies are also rejected when the payload is missing/oversized (>500
chars) or the model's self-reported `confidence` is below 0.5. The JSON
object is extracted from `{`…`}` so code fences or stray prose don't break
parsing. Model output is **never** executed as code or shell commands —
worst case it becomes a math expression string handed to Chronos's parser.

## Fallback guarantee

Every failure — CLI built without `--features ai`, model files missing,
ONNX error, unparseable reply, disallowed action, engine couldn't carry
the command out — falls back to the deterministic built-in English layer.
You always get at least the behaviour of plain `chronos ask` / the REPL,
plus a line telling you the local AI was unavailable and why.

## Limitations (honest list)

- **Speed**: capped at 96 new tokens. Exports with a KV cache
  (`past_key_values` inputs, like the default Qwen2.5 export) decode
  incrementally; plain exports without past inputs fall back to
  re-feeding the full sequence each step. On CPU the default 1.5B
  takes a few seconds per reply; smaller models are quicker.
- **Model format**: the runner adapts to the graph's declared inputs
  (`past_key_values.*`, `position_ids`) via session metadata
  (`crates/cli/src/ai_onnx.rs`). Empty-past shapes assume
  the default Qwen2.5-1.5B's 2 KV heads × 128 head-dim unless overridden with
  `CHRONOS_AI_KV_HEADS` / `CHRONOS_AI_HEAD_DIM`.
- **Quality**: a small model will misunderstand some phrasings. That's
  expected — validation + fallback exist precisely so a wrong JSON
  command degrades to the built-in English handling instead of a wrong
  answer. (The engines themselves remain the source of truth either way.)
- **Native only for now**: this wires the CLI. The browser build
  (`wasm_local_ai`) still uses the older heuristic translator in
  `local_ai.rs`.
