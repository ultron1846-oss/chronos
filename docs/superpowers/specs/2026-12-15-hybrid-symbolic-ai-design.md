# Hybrid Symbolic AI Design: Proof & Math Engine

## Intent & Why

Build a **zero-cost, browser-native AI** that excels at **formal reasoning, proof generation, and mathematics** — running entirely in WASM/WebGPU with no external dependencies, no API keys, and minimal resource footprint (~300KB base).

Core philosophy: **Algorithms over weights**. Use proven symbolic methods (SAT/SMT, CAS, theorem proving) for guaranteed-correct reasoning; add tiny neural components only where they genuinely help (intent parsing, tactic prediction).

## Goals

- **Primary**: Generate and verify mathematical proofs (algebra, calculus, number theory, logic)
- **Primary**: Solve math problems symbolically (not numerically)
- **Secondary**: Natural language → formal problem translation (optional tiny classifier)
- **Secondary**: Step-by-step proof explanations for learning
- **Non-goal**: Open-ended chat, creative writing, vague reasoning
- **Anti-goal**: Any cloud dependency, paid API, model weights >100KB, >1s cold start

## Constraints

| Constraint | Limit |
|------------|-------|
| Bundle size (base) | ≤500KB WASM (gzipped ≤150KB) |
| Cold start | ≤200ms in browser |
| Memory | ≤50MB heap |
| Runtime | Pure WASM + optional WebGPU |
| Cost | $0 — no servers, no APIs |
| Licensing | MIT/Apache-2.0 only |

## Approaches Considered

| Approach | Verdict |
|----------|---------|
| Pure LLM (TinyLlama/SmolLM) | ❌ Hallucinates proofs; large download; non-deterministic |
| Pure symbolic (Lean/Coq in WASM) | ❌ Too large (>10MB); steep learning curve |
| **Hybrid (this design)** | ✅ Best tradeoff: small, correct, extensible |
| Neuro-symbolic (DeepSeek-Prover style) | ❌ Requires training; weights too large |

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                      Browser (WASM + WebGPU)                │
├─────────────────────────────────────────────────────────────┤
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────────┐  │
│  │  Parser/     │  │  Core Engine │  │  Proof Renderer  │  │
│  │  Normalizer  │──▶│  (Rust/WASM) │──▶│  (LaTeX/HTML)    │  │
│  └──────────────┘  └──────────────┘  └──────────────────┘  │
│         │                │                    │             │
│         ▼                ▼                    ▼             │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────────┐  │
│  │  Optional    │  │  Math Core:  │  │  Verification:   │  │
│  │  Neural      │  │  • egg/egraph│  │  • Kernel proof  │  │
│  │  (intent,    │  │  • SAT/SMT   │  │    checker       │  │
│  │   tactic)    │  │  • CAS       │  │  • Certificates  │  │
│  └──────────────┘  └──────────────┘  └──────────────────┘  │
└─────────────────────────────────────────────────────────────┘
```

### Core Engine Modules (Rust → WASM)

| Module | Crate | Purpose | Size |
|--------|-------|---------|------|
| **E-graph / Equality Saturation** | `egg` / `egg-smol` | Term rewriting, algebraic simplification, canonicalization | ~150KB |
| **SAT/SMT Solving** | `minisat` / `microsmt` | Boolean constraints, arithmetic theory, quantifier-free | ~100KB |
| **Computer Algebra** | `symbolic` / custom | Derivatives, integrals, limits, series, polynomial ops | ~80KB |
| **Proof Kernel** | Custom (LCF-style) | Tiny trusted kernel; all proofs reduce to kernel primitives | ~30KB |
| **Tactic Language** | Custom | `apply`, `rw`, `simp`, `induction`, `linarith`, `ring`, `field` | ~40KB |

### Optional Neural Components (only if needed)

| Component | Size | Use Case |
|-----------|------|----------|
| Intent classifier (BERT-tiny quantized) | ~20KB | "solve x²+5x+6=0" → `quadratic_eq` |
| Tactic predictor (tiny Transformer) | ~30KB | Suggest next proof step |
| **Total optional** | **~50KB** | Load on demand |

## Input/Output Format

**Input (structured, extensible):**
```json
{
  "problem": "∀ n: ℕ, n² + n is even",
  "domain": "number_theory",
  "tactics": ["induction", "parity"],
  "output_format": "lean4"  // or "latex", "natural_language", "json"
}
```

**Output:**
```json
{
  "proof": "by induction on n...",
  "steps": [...],
  "verified": true,
  "certificate": "kernel_proof_object"
}
```

## Verification Strategy

1. **Kernel proof checker** — every proof reduces to ~10 primitive inferences; checker is <500 lines, auditable
2. **Certificate export** — proofs export as checkable objects (LFSC, Dedukti, or custom)
3. **Property testing** — QuickCheck-style random testing of algebraic simplifications
4. **Cross-validation** — optional: send problem to external CAS (Maxima, SymPy) for sanity check (dev only)

## Phased Delivery

| Phase | Deliverable | Target |
|-------|-------------|--------|
| **1. Core** | WASM bundle: egg + minisat + proof kernel; CLI `prove "n^2+n even"` | Week 1-2 |
| **2. Math** | CAS: derivatives, integrals, polynomial arithmetic, limits | Week 2-3 |
| **3. Tactics** | Tactic language + `induction`, `linarith`, `ring`, `field` | Week 3-4 |
| **4. Polish** | Web demo, LaTeX output, step-by-step explanation, benchmarks | Week 4-5 |
| **5. Optional** | Tiny neural intent classifier (load on demand) | Week 5+ |

## Risks & Mitigations

| Risk | Mitigation |
|------|------------|
| WASM size bloats | `wasm-opt -Oz`; `wee_alloc`; disable std; feature-gate modules |
| Proof kernel unsound | Keep kernel <500 lines; formal verification of kernel (optional) |
| Math coverage gaps | Start with algebra/arithmetic; add domains incrementally |
| WebGPU not available | Pure WASM fallback for all core; WebGPU only for optional neural |

## Builder Decisions (My Calls)

- **Language**: Rust → WASM (best size/performance/ecosystem)
- **Proof style**: LCF kernel + tactic language (Lean-like, not Coq)
- **Math backend**: `egg` for rewriting + custom CAS (not full SymPy port)
- **No default neural** — pure symbolic first; neural strictly opt-in
- **Output**: Lean 4 syntax (familiar, verifiable, growing ecosystem)

---

**Approval needed**: Confirm this design matches your vision. If approved, I'll write the detailed implementation plan next.