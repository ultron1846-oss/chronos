# Example: Linear Arithmetic Proof

**Mode:** Prove  
**Difficulty:** Beginner

## Input
```
x > 0 -> y > 0 -> x + y > 0
linarith
```

## Output
```
Proof completed in 1 step:
1. linarith
```

## Explanation
The `linarith` tactic uses Fourier-Motzkin elimination to solve linear arithmetic problems. Here it deduces x+y > 0 from x > 0 and y > 0.

---

## Try It Yourself
1. Open Chronos in **Prove** mode
2. Copy the input above (two lines)
3. Press `Ctrl+Enter`
4. Check the **Proof Panel**
