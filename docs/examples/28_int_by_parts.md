# Example: Integration by Parts

**Mode:** Calculus  
**Difficulty:** Advanced

## Input
```
x * exp(x)
integrate x
```

## Output
```
exp(x)*(x - 1)
```

## Explanation
Integration by parts: ∫x*e^x dx = x*e^x - ∫e^x dx = e^x(x-1). Chronos's integrator handles this automatically.

---

## Try It Yourself
1. Open Chronos in **Calculus** mode
2. Copy the input above (two lines)
3. Press `Ctrl+Enter`
4. Try: "x*sin(x)", "log(x)"
