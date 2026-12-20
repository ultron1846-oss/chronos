# Example: Natural Language Differentiation

**Mode:** Natural Language  
**Difficulty:** Beginner

## Input
```
differentiate sin(x^2) with respect to x
```

## Output
```
Command: differentiate sin(x^2) wrt x
Result: 2*x*cos(x^2)
Confidence: 95%
```

## Explanation
The natural language parser extracts intent (differentiate), expression (sin(x²)), and variable (x), then routes to the calculus engine.

---

## Try It Yourself
1. Open Chronos in **Natural Language** mode
2. Copy the input above
3. Press `Ctrl+Enter`
4. Try variations: "find the derivative of x cubed", "d/dx of e to the x"
