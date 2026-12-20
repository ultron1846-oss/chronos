# Example: Circle-Line Intersection

**Mode:** Gröbner  
**Difficulty:** Intermediate

## Input
```
x^2 + y^2 - 1
x + y - 1
x, y
```

## Output
```
g0 = x - 1
g1 = y
g2 = x
g3 = y - 1
```

## Explanation
Intersection of unit circle x²+y²=1 and line x+y=1. Solutions: (1,0) and (0,1). Gröbner basis reveals both intersection points.

---

## Try It Yourself
1. Open Chronos in **Gröbner** mode
2. Copy the input above (three lines)
3. Press `Ctrl+Enter`
