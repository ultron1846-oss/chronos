# Chronos Interactive Tutorial

Welcome to Chronos! This step-by-step guided tutorial will teach you the four core modes in under 10 minutes.

**Prerequisites:** A modern browser (Chrome, Firefox, Safari, Edge). No installation required.

---

## Getting Started

1. Open the [Chronos Web Demo](https://chronos.example.com) (or serve locally with `cargo run -- serve`)
2. You'll see the main interface with 6 mode tabs at the top
3. The left panel is your **Input**, the right panel is **Output**

---

## Mode 1: Calculate (2 minutes)

**Purpose:** Evaluate mathematical expressions with symbolic precision.

### Step 1 — Basic Arithmetic
Click the **Calculate** tab (already selected). In the input panel, type:
```
2 + 3 * 4
```
Press **Ctrl+Enter** (or click **Run**).

**Expected Output:** `14`

### Step 2 — Symbolic Constants
Replace the input with:
```
pi + e
```
Run it.

**Expected Output:** `π + e` (kept symbolic, not approximated)

### Step 3 — Complex Numbers
Try:
```
e^(i*pi) + 1
```
Run it.

**Expected Output:** `0` (Euler's identity!)

### Step 4 — Functions
Try:
```
sin(pi/2) + cos(0)
```
Run it.

**Expected Output:** `2`

> **Tip:** Use the **Examples** dropdown → "Basic Arithmetic", "Euler's Identity", "Trigonometric Identity" to load these instantly.

---

## Mode 2: Simplify (2 minutes)

**Purpose:** Reduce expressions to canonical form using e-graph rewriting (egg).

### Step 1 — Algebraic Expansion
Click the **Simplify** tab. Enter:
```
(x + 1)^2 - (x - 1)^2
```
Run it.

**Expected Output:** `4 * x`

### Step 2 — Trigonometric Identities
Try:
```
sin(x)^2 + cos(x)^2 + tan(x)*cot(x)
```
Run it.

**Expected Output:** `2`

### Step 3 — Logarithm Properties
Try:
```
log(a*b) - log(a) - log(b)
```
Run it.

**Expected Output:** `0`

### Step 4 — Rational Simplification
Try:
```
(x^2 - 1) / (x - 1)
```
Run it.

**Expected Output:** `x + 1` (with domain restriction x ≠ 1)

> **Tip:** The simplifier uses e-graphs — it finds the *globally* optimal form, not just local rewrites.

---

## Mode 3: Calculus (3 minutes)

**Purpose:** Differentiation, integration, series expansions, and limits.

### Step 1 — Derivative (Diff)
Click the **Calculus** tab. Enter:
```
x^3 + 2*x^2 - 5*x + 3
diff x
```
Run it.

**Expected Output:** `3*x^2 + 4*x - 5`

### Step 2 — Chain Rule
Try:
```
sin(x^2)
diff x
```
Run it.

**Expected Output:** `2*x*cos(x^2)`

### Step 3 — Indefinite Integral
Try:
```
3*x^2 + 2*x + 1
integrate x
```
Run it.

**Expected Output:** `x^3 + x^2 + x`

### Step 4 — Definite Integral
Try:
```
x^2
integrate x from 0 to 1
```
Run it.

**Expected Output:** `1/3`

### Step 5 — Taylor Series
Try:
```
sin(x)
series at x=0 order 8
```
Run it.

**Expected Output:** `x - x^3/6 + x^5/120 - x^7/5040`

> **Tip:** Calculus mode accepts multi-line input. First line = expression, subsequent lines = operations (`diff`, `integrate`, `series`, `limit`).

---

## Mode 4: Prove (3 minutes)

**Purpose:** Construct formal proofs using the LCF-style kernel and tactic language.

### Step 1 — Trivial Proof
Click the **Prove** tab. Enter:
```
x + y = y + x
rw add_comm
```
Run it.

**Expected Output:** Proof completed with 1 step (rewrite using commutativity)

### Step 2 — Ring Normalization
Try:
```
(x + y)^2 = x^2 + 2*x*y + y^2
ring
```
Run it.

**Expected Output:** Proof completed (ring tactic expands and normalizes both sides)

### Step 3 — Linear Arithmetic
Try:
```
x > 0 -> y > 0 -> x + y > 0
linarith
```
Run it.

**Expected Output:** Proof completed (Fourier-Motzkin elimination)

### Step 4 — Induction (Advanced)
Try:
```
forall n : nat, sum_{i=0}^n i = n*(n+1)/2
induction n with n ih
· simp
· simp_all [sum_range_succ, Nat.mul_add, Nat.add_mul]
  <;> ring_nf at * <;> nlinarith
```
Run it.

**Expected Output:** Proof completed by induction on `n`

> **Tip:** The **Proof Panel** (bottom) shows each step. Click steps to expand/collapse. Use **Export** to save as Lean 4, LaTeX, or JSON.

---

## Bonus: Gröbner Bases (1 minute)

Click the **Gröbner** tab. Enter:
```
x^2 + y^2 - 1
x + y - 1
x, y
```
Run it.

**Expected Output:** Gröbner basis showing intersection points of circle and line.

---

## Bonus: Natural Language (1 minute)

Click the **Natural Language** tab. Try:
```
differentiate sin(x^2) with respect to x
integrate x^2 from 0 to 1
prove (x+y)^2 = x^2 + 2xy + y^2
```
Run each.

**Expected Output:** Auto-parsed and executed with confidence scores.

---

## Keyboard Shortcuts

| Shortcut | Action |
|----------|--------|
| `Ctrl+Enter` | Run computation |
| `Esc` | Clear all |
| `Ctrl+/` | Show shortcuts |
| `Ctrl+Shift+T` | Toggle theme |
| `Ctrl+Shift+C` | Copy output |
| `Ctrl+Shift+L` | Toggle line numbers |

---

## Next Steps

- **Explore Examples:** 20+ runnable examples in the Examples dropdown
- **Read Architecture:** [docs/ARCHITECTURE.md](ARCHITECTURE.md) for system design
- **Local AI Setup:** [docs/LOCAL_AI.md](LOCAL_AI.md) for offline neural augmentation
- **Contribute:** [CONTRIBUTING.md](../CONTRIBUTING.md) for development workflow

---

## Troubleshooting

| Issue | Solution |
|-------|----------|
| WASM fails to load | Use HTTPS or localhost; check browser console for CORS errors |
| Slow first run | Model downloads (~80MB–2.3GB) cached in IndexedDB |
| WebGPU unavailable | Falls back to WASM; enable `webgpu` flag in browser |
| Proof tactics not found | Ensure goal syntax matches tactic expectations |

---

*Tutorial completed! You now know the four core modes. Happy proving! 🎉*