# Example: Linear System with Gröbner Basis

**Mode:** Gröbner  
**Difficulty:** Beginner

## Input
```
x + y - 1
2*x - y - 1
x, y
```

## Output
```
g0 = x - 2/3
g1 = y - 1/3
```

## Explanation
Solves the linear system x + y = 1, 2x - y = 1. Gröbner basis in grevlex order triangularizes to x=2/3, y=1/3.

---

## Try It Yourself
1. Open Chronos in **Gröbner** mode
2. Copy the input above (three lines: polynomials then variables)
3. Press `Ctrl+Enter`
