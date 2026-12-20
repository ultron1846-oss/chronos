# Example: Three Variable System

**Mode:** Gröbner  
**Difficulty:** Intermediate

## Input
```
x^2 + y^2 + z^2 - 1
x + y + z - 1
x*y + y*z + z*x - 1
x, y, z
```

## Output
```
g0 = z^3 - z^2 + 1/3*z - 1/27
g1 = y + z - 2/3
g2 = x + z - 2/3
```

## Explanation
System of 3 equations in 3 variables. Gröbner basis eliminates x,y to get cubic in z, then back-substitutes.

---

## Try It Yourself
1. Open Chronos in **Gröbner** mode
2. Copy the input above (four lines)
3. Press `Ctrl+Enter`
