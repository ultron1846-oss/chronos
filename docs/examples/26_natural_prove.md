# Example: Natural Language Proof

**Mode:** Natural Language  
**Difficulty:** Intermediate

## Input
```
prove (x+y)^2 = x^2 + 2*x*y + y^2
```

## Output
```
Command: prove (x + y)^2 = x^2 + 2*x*y + y^2
Result: Proof completed (ring tactic)
Confidence: 92%
```

## Explanation
Parser recognizes "prove" keyword, extracts goal, routes to proof engine with auto tactic selection (ring).

---

## Try It Yourself
1. Open Chronos in **Natural Language** mode
2. Copy the input above
3. Press `Ctrl+Enter`
4. Try: "prove x + 0 = x", "prove x > 0 -> x + 1 > 1"
