# Example: Polynomial Factorization via Gröbner

**Mode:** Gröbner  
**Difficulty:** Advanced

## Input
```
x^4 - 1
x
```

## Output
```
g0 = x - 1
g1 = x + 1
g2 = x^2 + 1
```

## Explanation
Gröbner basis of x⁴-1 over single variable gives the factorization: (x-1)(x+1)(x²+1). The basis elements are the irreducible factors.

---

## Try It Yourself
1. Open Chronos in **Gröbner** mode
2. Copy the input above (two lines: polynomial then variable)
3. Press `Ctrl+Enter`
4. Try: "x^3 - 1", "x^5 - 1"
