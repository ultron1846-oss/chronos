# Chronos super-brain (optional LLM fallback)

Chronos answers questions with its own built-in engines first: symbolic
math (differentiate/integrate/solve/simplify/prove), word-problem
solvers (interest, geometry, statistics, number theory, dates,
conversions…), and a general-knowledge base. Those need no network
and no API key.

If you want Chronos to also handle *arbitrary* questions — history,
science, opinions, explanations, anything — build it with the `llm`
feature and point it at any **OpenAI-compatible** chat API. Whatever
the built-in engines can't answer is then sent to the model; if the
model is unreachable or unconfigured, Chronos falls back to its
honest "I don't know".

## Build

```sh
cargo build -p chronos-cli --features llm
# or: cargo install --path crates/cli --features llm
```

The `llm` feature pulls in [`ureq`](https://crates.io/crates/ureq)
with rustls (no system OpenSSL needed).

## Configure (environment variables)

| Variable | Meaning | Default |
|---|---|---|
| `CHRONOS_LLM_API_KEY` | API key (Bearer token) | — (required unless `BASE_URL` is set) |
| `CHRONOS_LLM_BASE_URL` | API root, e.g. `https://api.openai.com/v1` | `https://api.openai.com/v1` |
| `CHRONOS_LLM_MODEL` | Model name | `gpt-4o-mini` |

The brain wakes up when **either** `CHRONOS_LLM_API_KEY` **or**
`CHRONOS_LLM_BASE_URL` is set. Requests go to
`{BASE_URL}/chat/completions` with a 30-second timeout.

### Examples

OpenAI:

```sh
export CHRONOS_LLM_API_KEY=sk-...
export CHRONOS_LLM_MODEL=gpt-4o-mini
chronos ask -q "Explain why the sky is blue in two sentences"
```

OpenRouter (many models behind one key):

```sh
export CHRONOS_LLM_API_KEY=sk-or-...
export CHRONOS_LLM_BASE_URL=https://openrouter.ai/api/v1
export CHRONOS_LLM_MODEL=anthropic/claude-sonnet-4.5
```

Local model with [Ollama](https://ollama.com) (no key needed):

```sh
ollama pull llama3.1
export CHRONOS_LLM_BASE_URL=http://localhost:11434/v1
export CHRONOS_LLM_MODEL=llama3.1
chronos
```

## Behaviour notes

- Built-in engines still answer first, so math word problems keep
  their worked, step-by-step answers and never cost an API call.
- The API key is only ever sent to your configured endpoint as a
  Bearer token; it is never printed. Set `CHRONOS_DEBUG=1` to see
  (key-free) diagnostics on stderr.
- Without `--features llm`, or without the env vars, behaviour is
  identical to a stock build.
