# Chronos Web Demo

Zero-cost, in-browser symbolic AI for mathematical proofs and reasoning.

## Features

- **Calculate**: Evaluate mathematical expressions
- **Simplify**: Algebraic simplification using e-graphs
- **Calculus**: Differentiation, integration, series expansion
- **Gröbner**: Polynomial system solving
- **Prove**: LCF-style proof checking with tactics

## Quick Start

```bash
# Build WASM module (requires Rust + wasm-pack)
cd ../crates/cli
wasm-pack build --target web --out-dir ../../web/pkg --release --features wasm

# Install dependencies and start dev server
cd ../../web
npm install
npm run dev
```

## Commands

| Command | Description |
|---------|-------------|
| `npm run dev` | Start development server |
| `npm run build` | Build for production |
| `npm run preview` | Preview production build |
| `npm run wasm:build` | Build WASM in release mode |
| `npm run wasm:dev` | Build WASM in debug mode |

## Keyboard Shortcuts

| Shortcut | Action |
|----------|--------|
| `Ctrl+Enter` | Run computation |
| `Esc` | Clear input |
| `Tab` | Insert 2 spaces in editor |

## Architecture

```
web/
├── src/
│   ├── main.ts           # Entry point
│   ├── App.ts            # Main application
│   ├── components/       # UI components
│   │   ├── EditorPanel.ts
│   │   ├── OutputPanel.ts
│   │   ├── ProofPanel.ts
│   │   └── StatusBar.ts
│   ├── utils/
│   │   ├── engine.ts     # WASM engine wrapper
│   │   ├── wasm.ts       # WASM module loader
│   │   └── examples.ts   # Example library
│   └── styles/
│       └── main.css      # All styles
├── public/               # Static assets
├── index.html            # HTML template
├── package.json
├── vite.config.ts
└── tsconfig.json
```

## WASM API

The `ChronosEngine` class exposes:

```typescript
const engine = new ChronosEngine();

// Calculate/simplify
await engine.calculate("2 + 2");
await engine.simplify("(x+1)^2 - (x-1)^2");

// Calculus
await engine.calculus("x^3 + 2*x\ndiff x");
await engine.calculus("sin(x)\nintegrate x from 0 to pi");
await engine.calculus("exp(x)\nseries at x=0 order 6");

// Gröbner basis
await engine.groebner("x + y - 1\n2*x - y - 1\nx, y");

// Proofs
await engine.prove("x + y = y + x\nrw add_comm");
```

## Size Budgets

| Asset | Budget (raw) | Budget (gzipped) |
|-------|-------------|------------------|
| WASM  | 3 MB        | 1 MB             |
| JS    | 500 KB      | 150 KB           |
| Total | 4 MB        | 1.2 MB           |

## Browser Support

- Chrome 80+
- Firefox 75+
- Safari 14+
- Edge 80+

Requires WebAssembly and ES2020 support.

## License

MIT OR Apache-2.0