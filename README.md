# Chronos: Zero-Cost Symbolic AI

A browser-native, zero-dependency symbolic AI system for mathematical reasoning, theorem proving, and computer algebra. Runs entirely in WebAssembly with zero monetary cost.

## Features

- **Pure Symbolic Reasoning**: No neural weights, no training, no API keys
- **Zero Cost**: Runs entirely client-side, no cloud dependencies
- **Minimal Resources**: ~300KB WASM binary, <50MB RAM
- **Mathematical Proofs**: LCF-style kernel with tactic language
- **Computer Algebra**: Differentiation, integration, series, Gröbner bases
- **Extensible**: Science, logic, coding, research domains planned

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                    Browser (WASM + WebGPU)                  │
├─────────────────────────────────────────────────────────────┤
│  ┌──────────┐  ┌──────────┐  ┌──────────────┐  ┌────────┐  │
│  │ Parser   │──▶│ Core     │──▶│ Simplifier   │──▶│ Proof  │  │
│  │ LaTeX/   │   │ Expr DAG │   │ (egg e-graph)│   │ Kernel │  │
│  │ ASCII    │   │ Hash-con │   │              │   │        │  │
│  └──────────┘   └──────────┘   └──────────────┘   └────────┘  │
│       │            │               │               │           │
│       ▼            ▼               ▼               ▼           │
│  ┌──────────────────────────────────────────────────────┐     │
│  │              Calculus / Polynomial / Verify          │     │
│  │  • diff/integrate  • Gröbner bases  • SMT checking   │     │
│  │  • series/limits   • factorization  • cross-check    │     │
│  └──────────────────────────────────────────────────────┘     │
└─────────────────────────────────────────────────────────────┘
```

## Crates

| Crate | Description |
|-------|-------------|
| `chronos-core` | Expression DAG, hash-consing, pretty printing, serialization |
| `chronos-parser` | LaTeX and ASCII math parsers (pest) |
| `chronos-simplify` | E-graph based simplification (egg) |
| `chronos-calculus` | Differentiation, integration, series, special functions |
| `chronos-polynomial` | Sparse polynomials, F4 Gröbner bases, factorization |
| `chronos-proof` | LCF kernel, tactic language (linarith, ring, norm_num, etc.) |
| `chronos-verify` | Independent proof checker, SMT integration, cross-validation |
| `chronos-cli` | Native CLI + WASM bindings (wasm-bindgen) |

## Quick Start

### Native CLI
```bash
cargo build --release
./target/release/chronos parse "x^2 + 2*x + 1"
./target/release/chronos simplify "x + 0"
./target/release/chronos diff "sin(x^2)" --variable x
./target/release/chronos integrate "x^2" --variable x
./target/release/chronos series "exp(x)" --variable x --center 0 --order 5
./target/release/chronos groebner "x^2+y^2-1, x-y" --variables x,y
```

### WASM (Browser)
```bash
cd crates/cli
wasm-pack build --target web --out-dir ../../pkg --release
```

```javascript
import init, { ChronosEngine } from './pkg/chronos.js';

await init();
const engine = new ChronosEngine();

// Parse
const result = engine.parse("x^2 + 1");
console.log(result.ascii); // "x^2 + 1"

// Simplify
const simplified = engine.simplify(result.expr_id);
console.log(simplified.ascii);

// Differentiate
const deriv = engine.differentiate(result.expr_id, "x");
console.log(deriv.ascii); // "2 * x"

// Integrate
const integral = engine.integrate(result.expr_id, "x");
console.log(integral.ascii); // "x^3/3 + x"

// Series
const series = engine.series(result.expr_id, "x", "0", 3);
console.log(series.ascii);

// Prove
const proof = engine.prove("x = x", "trivial");
console.log(proof.proof);
```

## Proof System

```rust
use chronos_proof::{Kernel, ProofBuilder, TacticInterpreter};

let interner = Interner::new();
let kernel = Kernel::new(interner);
let mut interp = TacticInterpreter::new(kernel);

let mut builder = ProofBuilder::new(interp.kernel);
builder.goal(parse_auto(&mut builder.state.hypotheses, "x + 0 = x").unwrap());
builder.tactic("simp", vec![])?;
let proof = builder.done()?;
```

Tactics available:
- `apply` - Apply lemma
- `rw` - Rewrite using equality
- `simp` - Simplify
- `induction` - Mathematical induction
- `linarith` - Linear arithmetic (Fourier-Motzkin)
- `ring` - Ring normalization
- `field` - Field normalization
- `norm_num` - Certified numerical computation
- `trivial` - Close trivial goals

## Building

```bash
# Native
cargo build --release

# WASM
cd crates/cli && wasm-pack build --target web --out-dir ../../pkg --release

# With all features
cargo build --all-features

# Run tests
cargo test --all-features

# Run benchmarks
cargo bench
```

## WASM Size Optimization

The WASM binary is optimized for minimal size:
- `opt-level = "z"` (size optimization)
- LTO enabled
- `wee_alloc` allocator (~1KB)
- `panic = "abort"` (no unwinding)
- Feature-gated optional modules
- `strip = true`

Target: **< 500KB gzipped** (~3MB raw)

## Roadmap

| Phase | Weeks | Focus |
|-------|-------|-------|
| 1 | 1-4 | Core: Expr DAG, parser, basic simplify, diff |
| 2 | 5-8 | Simplification engine (egg) |
| 3 | 9-16 | Polynomials, calculus, series, special functions |
| 4 | 17-24 | Proof kernel, tactics, certificates |
| 5 | 25-28 | Web demo, benchmarks, docs |
| 6 | 29-36 | Science domain (physics, chem, bio) |
| 7 | 37-44 | Logic & model checking |
| 8 | 45-52 | Code synthesis |
| 9 | 53-58 | Research assistant |
| 10 | 59-64 | Neural augmentation (optional) |

## License

MIT OR Apache-2.0

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Run `cargo fmt`, `cargo clippy`, `cargo test`
5. Submit a PR

## Design Principles

1. **Algorithms over weights** - Pure symbolic reasoning
2. **Local-first** - No cloud, no API keys
3. **Minimal dependencies** - All MIT/Apache-2.0, no GPL
4. **WASM-native** - Optimized for browser deployment
5. **Verified** - Kernel formally verified, cross-checked
6. **Extensible** - Plugin architecture for domains