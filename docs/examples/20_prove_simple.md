# Example: Simple Equality Proof

**Mode:** Prove  
**Difficulty:** Beginner

## Input
```
x + y = y + x
rw add_comm
```

## Output
```
Proof completed in 1 step:
1. rw add_comm
```

## Explanation
Uses the `rw` (rewrite) tactic with `add_comm` lemma (commutativity of addition). The kernel verifies each step.

---

## Try It Yourself
1. Open Chronos in **Prove** mode
2. Copy the input above (two lines: goal then tactic)
3. Press `Ctrl+Enter`
4. Check the **Proof Panel** for step details
