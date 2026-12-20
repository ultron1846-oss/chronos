# Example: Natural Language Integration

**Mode:** Natural Language  
**Difficulty:** Beginner

## Input
```
integrate x^2 from 0 to 1
```

## Output
```
Command: integrate x^2 x from 0 to 1
Result: 1/3
Confidence: 98%
```

## Explanation
Parser recognizes definite integral with limits. Routes to calculus engine with variable x, lower=0, upper=1.

---

## Try It Yourself
1. Open Chronos in **Natural Language** mode
2. Copy the input above
3. Press `Ctrl+Enter`
4. Try: "integrate sin(x) from 0 to pi", "antiderivative of x*e^x"
