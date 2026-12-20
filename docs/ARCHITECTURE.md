# Chronos Architecture Guide

*Accurate for codebase as of v0.1.0*

---

## Overview

Chronos is a **zero-cost, in-browser neuro-symbolic AI** for mathematical reasoning and theorem proving. It combines a symbolic mathematics engine (Core, Calculus, Polynomial, Proof) with neural augmentation (LocalAI, Multi-AI Router) — all running client-side via WASM/WebGPU.

```
┌─────────────────────────────────────────────────────────────────────┐
│                        Browser / Native App                          │
├─────────────────────────────────────────────────────────────────────┤
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────────────┐  │
│  │   Frontend  │  │    WASM     │  │         Native (Tauri)       │  │
│  │  (TypeScript)│──│  (Rust)     │──│  ┌─────────────────────────┐ │  │
│  │  - Editor   │  │  - Core     │  │  │ LocalAIEngine (ONNX)     │ │  │
│  │  - Output   │  │  - Calculus │  │  │ MultiAiRouter             │ │  │
│  │  - Proof    │  │  - Proof    │  │  │ Native HTTP Server        │ │  │
│  │  - Status   │  │  - Neural   │  │  └─────────────────────────┘ │  │
│  └─────────────┘  └─────────────┘  └─────────────────────────────┘  │
└─────────────────────────────────────────────────────────────────────┘
```

---

## Crate Dependency Graph

```
chronos-core (hash-consed Expr DAG, Interner, SymbolTable)
    │
    ├── chronos-parser (LaTeX/ASCII → ExprId)
    ├── chronos-polynomial (Gröbner basis F4, factorization)
    ├── chronos-calculus (diff, integrate, series, limits)
    ├── chronos-simplify (egg e-graph rewriting)
    ├── chronos-proof (LCF kernel, 11 tactics, Lean/Dedukti export)
    ├── chronos-verify (cross-check with external CAS)
    ├── chronos-science (physics, chemistry, quantum, thermodynamics)
    ├── chronos-synthesis (program synthesis, CEGIS)
    ├── chronos-logic (FOL, modal, temporal, SAT, planning)
    ├── chronos-neural (ONNX, LocalAI, Multi-AI Router, tactic prediction)
    │
    └── chronos-cli (WASM bindings, native HTTP server, CLI)
```

---

## Core Data Structures

### Expr DAG (chronos-core)

- **ExprId**: `u32` handle to interned expression (O(1) equality)
- **Interner**: Hash-consed storage (`HashMap<Expr, u32>` + `Vec<Expr>`)
- **Expr**: Enum with 18 variants (Var, Int, Rat, Float, Add, Mul, Pow, Fun, Neg, Sub, Div, Deriv, Integral, Limit, Matrix, Piecewise)
- **ExprBuilder**: Canonical construction (flattens Add/Mul, sorts for commutativity)
- **SymbolTable**: String ↔ SymbolId interning

### Proof Kernel (chronos-proof)

- **Kernel**: LCF-style trusted core, only constructs primitive `Proof` terms
- **Proof**: 18 primitives (Refl, Symm, Trans, Cong, Beta, Induction, Cases, Rewrite, Simp, Trivial, Assume, Mp, ForallIntro/Elim, ExistsIntro/Elim)
- **TacticState**: Goals, hypotheses, variables, owned `Interner`
- **Tactic**: Trait with `apply(&mut TacticState, &Goal) -> TacticResult`
- **11 Built-in Tactics**: apply, rw, simp, induction, cases, linarith, ring, field, norm_num, trivial, assume

---

## Neuro-Symbolic Integration

### LocalAIEngine (chronos-neural)

- **WASM**: ONNX Runtime Web + WebGPU/WASM execution providers
- **Native**: Mock implementation for testing (deterministic responses)
- **Models**: Phi-3.5-mini (3.8B), Qwen2.5 (0.5B/1.5B), SmolLM2 (135M) — all INT4 quantized
- **Capabilities**: tactic prediction, premise selection, guided search, natural language translation

### MultiAiRouter (chronos-neural)

- **Handlers**: PatternParser (always), Phi-3.5-mini, CodeLlama, Colab, Kaggle, HF, GitHub Models, TogetherAI, Replicate
- **Strategies**: BestSingle, Consensus, Ensemble, SpecialtyFirst, Parallel
- **Priority-based routing** (lower = higher priority)

---

## WASM Bindings (chronos-cli)

### ChronosEngine (WASM)

- `parse(input, format?) → ParseResult`
- `differentiate(expr_id, variable) → CalculusResult`
- `integrate(expr_id, variable, lower?, upper?) → CalculusResult`
- `series(expr_id, variable, center, order) → CalculusResult`
- `groebner(expressions[], variables[], order?) → JSON string`
- `cross_check(expr_id, system?) → JSON string`
- `route_natural_language(input) → JSON string` (pattern parser)
- `route_natural_language_local(input) → JSON string` (LocalAI WASM)
- `to_latex/to_ascii/to_mathml/to_json/from_json`

### Native HTTP Server

- Axum + Tower-HTTP static file serving
- SPA fallback (index.html for unmatched routes)
- `/pkg` → WASM modules, `/*` → web/dist with SPA fallback
- Binds 127.0.0.1:PORT only, graceful shutdown on SIGINT

---

## Native Desktop (Tauri)

```
src-tauri/
├── tauri.conf.json          # App config, CSP, sidecar
├── Cargo.toml               # Tauri deps, sidecar build
├── src/main.rs              # Entry point, menu, tray, invoke handlers
├── build.rs                 # Copies chronos binary as sidecar
└── .github/workflows/       # 3-platform build + release
```

**Sidecar**: `chronos` binary (same as `serve` command) runs native HTTP server  
**WebView**: Loads `web/dist/` (same WASM frontend)  
**Invoke Commands**: `local_ai_translate`, `local_ai_predict_tactic`, `local_ai_select_premises`

---

## Data Flow

```
User Input (LaTeX/ASCII/Natural Language)
        │
        ▼
┌───────────────────┐
│   Parser          │  ──▶ ExprId (hash-consed)
│   (pest grammar)  │
└───────────────────┘
        │
        ▼
┌───────────────────┐
│   Core (Expr DAG) │  ──▶ Canonical ExprId
│   (interner)      │
└───────────────────┘
        │
        ├──▶ Simplify (egg e-graph) ──▶ Simplified ExprId
        ├──▶ Calculus (diff/integrate/series) ──▶ Result ExprId
        ├──▶ Polynomial (Gröbner) ──▶ Basis polynomials
        ├──▶ Proof (tactic interpreter) ──▶ Proof object
        └──▶ Neural (LocalAI/Router) ──▶ Tactic suggestions / NL translation
        │
        ▼
┌───────────────────┐
│   Serialization   │  ──▶ LaTeX / ASCII / MathML / JSON
│   (to_*)          │
└───────────────────┘
```

---

## Zero-Cost Guarantees

- **No API keys required** — LocalAI runs entirely client-side
- **No cloud dependencies** — Cloud handlers are optional fallbacks
- **No server required** — WASM runs in browser; native binary is self-contained
- **Model weights cached** — Downloaded once (~80MB–2.3GB), stored in IndexedDB / filesystem
- **Binary size budgets**: WASM < 3MB (core), native binary < 15MB

---

## Security

- **WASM sandbox** — No filesystem/network access beyond fetch
- **Native server** — Binds 127.0.0.1 only, no external exposure
- **CSP headers** — `default-src 'self'; script-src 'self' 'wasm-unsafe-eval'`
- **No telemetry** — Zero tracking, no analytics
- **Model verification** — SHA256 checksums for downloaded weights

---

## Deployment Modes

| Mode | Frontend | Backend | Models | Use Case |
|------|----------|---------|--------|----------|
| **Website** | `web/dist/` on GitHub Pages | None (WASM only) | Downloaded on-demand | Shareable link, zero install |
| **Native CLI** | `web/dist/` served locally | `chronos serve` (Axum) | Local files (`~/.chronos/models/`) | Offline, automation |
| **Tauri App** | WebView loads `web/dist/` | Sidecar `chronos` binary | Local files + auto-update | Desktop UX, file associations |

---

## Extension Points

1. **New Tactics**: Implement `Tactic` trait, register in `TacticInterpreter::register_builtin_tactics()`
2. **New AI Handlers**: Implement `AiHandler` trait, add to `MultiAiRouter::new()`
3. **New Math Domains**: Add crate (e.g., `chronos-topology`), wire into `chronos-cli` features
4. **New Export Formats**: Implement in `chronos-proof/src/export.rs`

---

## Testing Strategy

| Layer | Tool | Command |
|-------|------|---------|
| Unit (Rust) | `cargo test` | `cargo test --all-features` |
| Unit (TS) | Vitest | `npm test` |
| WASM | wasm-pack test | `wasm-pack test --headless --firefox` |
| Integration | Tauri | `cargo tauri test` |
| E2E | Playwright | `npm run e2e` |

---

## Release Process

1. `cargo release` — bumps version, updates CHANGELOG, tags git
2. GitHub Actions: matrix build (3 OS × stable/beta/nightly)
3. Artifacts: `.app`, `.msi`, `.AppImage`, WASM pkg, binary
4. GitHub Release: auto-generated notes, assets attached
5. npm publish: `web/` package (if configured)

---

## Future Directions

- **AlphaProof-style RL**: Self-play proof search with neural guidance
- **Formal Verification**: Export to Lean 4 / Coq with proof certificates
- **Distributed Proving**: Multi-client proof search via WebRTC
- **Plugin System**: Dynamic tactic/AI handler loading at runtime