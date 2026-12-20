# Example: Induction Proof

**Mode:** Prove  
**Difficulty:** Advanced

## Input
```
forall n : nat, sum_{i=0}^n i = n*(n+1)/2
induction n with n ih
· simp
· simp_all [sum_range_succ, Nat.mul_add, Nat.add_mul]
  <;> ring_nf at * <;> nlinarith
```

## Output
```
Proof completed in 3 steps:
1. induction n with n ih
2. simp (base case n=0)
3. simp_all [sum_range_succ, Nat.mul_add, Nat.add_mul]; ring_nf at *; nlinarith (inductive step)
```

## Explanation
Proves the sum of first n naturals formula by induction:
- Base case (n=0): 0 = 0*1/2 ✓
- Inductive step: assumes true for n, proves for n+1 using algebraic manipulation

---

## Try It Yourself
1. Open Chronos in **Prove** mode
2. Copy the input above (multiple lines)
3. Press `Ctrl+Enter`
4. Expand steps in the **Proof Panel** to see induction structure
