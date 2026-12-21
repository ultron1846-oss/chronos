// Certified numerical computation: norm_num tactic

use super::kernel::{Kernel, Proof, Theorem};
use chronos_core::{Expr, ExprBuilder, ExprId, Interner, SymbolId};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};
use std::collections::HashMap;

/// Certified numerical computation
pub struct NormNum {
    /// Cache for computed values
    cache: HashMap<ExprId, BigRational>,
}

impl NormNum {
    pub fn new() -> Self {
        Self {
            cache: HashMap::new(),
        }
    }

    /// Evaluate an expression numerically with proof
    pub fn eval(&mut self, interner: &Interner, expr: ExprId) -> Result<BigRational, String> {
        if let Some(cached) = self.cache.get(&expr) {
            return Ok(cached.clone());
        }

        let e = interner.get(expr);
        let result = match e {
            Expr::Int(n) => BigRational::from(n.clone()),
            Expr::Rat(r) => r.clone(),
            Expr::Float(f) => {
                // Convert float to rational (approximate)
                BigRational::from_float(f.0).ok_or("Float to rational failed")?
            }
            Expr::Add(args) => {
                let mut sum = BigRational::zero();
                for arg in args {
                    sum += self.eval(interner, *arg)?;
                }
                sum
            }
            Expr::Mul(args) => {
                let mut prod = BigRational::one();
                for arg in args {
                    prod *= self.eval(interner, *arg)?;
                }
                prod
            }
            Expr::Pow(base, exp) => {
                let b = self.eval(interner, *base)?;
                if let Expr::Int(n) = interner.get(*exp) {
                    let n_i64: i64 = n.clone().try_into().map_err(|_| "Exponent too large")?;
                    if n_i64 >= 0 {
                        b.pow(n_i64 as i32)
                    } else {
                        (BigRational::one() / b).pow((-n_i64) as i32)
                    }
                } else {
                    return Err("Non-integer exponent".to_string());
                }
            }
            Expr::Sub(a, b) => {
                let va = self.eval(interner, *a)?;
                let vb = self.eval(interner, *b)?;
                va - vb
            }
            Expr::Div(a, b) => {
                let va = self.eval(interner, *a)?;
                let vb = self.eval(interner, *b)?;
                if vb.is_zero() {
                    return Err("Division by zero".to_string());
                }
                va / vb
            }
            Expr::Neg(e) => {
                let v = self.eval(interner, *e)?;
                -v
            }
            Expr::Fun(name, args) => {
                let fname = chronos_core::symbol::symbol_str(*name);
                match fname {
                    "abs" => {
                        let v = self.eval(interner, args[0])?;
                        if v < BigRational::zero() { -v } else { v }
                    }
                    "max" => {
                        let v1 = self.eval(interner, args[0])?;
                        let v2 = self.eval(interner, args[1])?;
                        if v1 > v2 { v1 } else { v2 }
                    }
                    "min" => {
                        let v1 = self.eval(interner, args[0])?;
                        let v2 = self.eval(interner, args[1])?;
                        if v1 < v2 { v1 } else { v2 }
                    }
                    _ => return Err(format!("Unknown function: {}", fname)),
                }
            }
            _ => return Err("Cannot evaluate numerically".to_string()),
        };

        self.cache.insert(expr, result.clone());
        Ok(result)
    }

    /// Check if two expressions are numerically equal
    pub fn are_equal(
        &mut self,
        interner: &Interner,
        a: ExprId,
        b: ExprId,
    ) -> Result<bool, String> {
        let va = self.eval(interner, a)?;
        let vb = self.eval(interner, b)?;
        Ok(va == vb)
    }

    /// Prove numerical equality with certificate
    pub fn prove_eq(
        &mut self,
        interner: &mut Interner,
        a: ExprId,
        b: ExprId,
    ) -> Result<Proof, String> {
        if self.are_equal(interner, a, b)? {
            Ok(Proof::Simp(interner.intern(Expr::Fun(
                chronos_core::symbol::intern("="),
                smallvec::smallvec![a, b],
            ))))
        } else {
            Err("Expressions not equal".to_string())
        }
    }

    /// Evaluate with interval arithmetic for bounds
    pub fn eval_interval(
        &mut self,
        interner: &Interner,
        expr: ExprId,
        var_bounds: &[(SymbolId, (BigRational, BigRational))],
    ) -> Result<(BigRational, BigRational), String> {
        // Returns (lower_bound, upper_bound)
        let e = interner.get(expr);
        match e {
            Expr::Var(sym) => {
                for (v, (lo, hi)) in var_bounds {
                    if v == sym {
                        return Ok((lo.clone(), hi.clone()));
                    }
                }
                Err("Unbounded variable".to_string())
            }
            Expr::Int(n) => {
                let r = BigRational::from(n.clone());
                Ok((r.clone(), r))
            }
            Expr::Rat(r) => Ok((r.clone(), r.clone())),
            Expr::Add(args) => {
                let mut lo = BigRational::zero();
                let mut hi = BigRational::zero();
                for arg in args {
                    let (a, b) = self.eval_interval(interner, *arg, var_bounds)?;
                    lo += a;
                    hi += b;
                }
                Ok((lo, hi))
            }
            Expr::Mul(args) => {
                // Interval multiplication
                let mut intervals = Vec::new();
                for arg in args {
                    intervals.push(self.eval_interval(interner, *arg, var_bounds)?);
                }
                // Compute all combinations
                let mut products = Vec::new();
                for (a, b) in &intervals {
                    for (c, d) in &intervals {
                        products.push(a * c);
                        products.push(a * d);
                        products.push(b * c);
                        products.push(b * d);
                    }
                }
                let lo = products.iter().min().unwrap().clone();
                let hi = products.iter().max().unwrap().clone();
                Ok((lo, hi))
            }
            Expr::Sub(a, b) => {
                let (alo, ahi) = self.eval_interval(interner, *a, var_bounds)?;
                let (blo, bhi) = self.eval_interval(interner, *b, var_bounds)?;
                Ok((alo - bhi, ahi - blo))
            }
            Expr::Div(a, b) => {
                let (alo, ahi) = self.eval_interval(interner, *a, var_bounds)?;
                let (blo, bhi) = self.eval_interval(interner, *b, var_bounds)?;

                if blo <= BigRational::zero() && bhi >= BigRational::zero() {
                    return Err("Division by interval containing zero".to_string());
                }

                let candidates = [alo.clone() / blo.clone(), alo.clone() / bhi.clone(), ahi.clone() / blo.clone(), ahi / bhi];
                let lo = candidates.iter().min().unwrap().clone();
                let hi = candidates.iter().max().unwrap().clone();
                Ok((lo, hi))
            }
            Expr::Neg(e) => {
                let (lo, hi) = self.eval_interval(interner, *e, var_bounds)?;
                Ok((-hi, -lo))
            }
            _ => Err("Interval evaluation not supported for this expression".to_string()),
        }
    }
}

/// Main norm_num tactic
pub fn norm_num(
    interner: &mut Interner,
    goal: ExprId,
) -> Result<Proof, String> {
    let mut norm = NormNum::new();

    // Check if goal is an equality
    let e = interner.get(goal);
    match e {
        Expr::Fun(sym, args) if args.len() == 2 => {
            let fname = chronos_core::symbol::symbol_str(*sym);
            if fname == "=" {
                let proof = norm.prove_eq(interner, args[0], args[1])?;
                Ok(proof)
            } else {
                Err("norm_num: goal must be an equality".to_string())
            }
        }
        _ => Err("norm_num: goal must be an equality".to_string()),
    }
}

/// Extended norm_num with more functions
pub fn norm_num_ext(
    interner: &mut Interner,
    goal: ExprId,
) -> Result<Proof, String> {
    // Would support more functions: sqrt, trig, etc.
    norm_num(interner, goal)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::{Interner, ExprBuilder};
    use chronos_core::symbol::intern;

    #[test]
    fn test_norm_num_basic() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let expr = { let __chronos_t1 = &[builder.int(2), builder.int(3)]; builder.add(__chronos_t1) };
        let goal = { let __chronos_t2 = &[expr, builder.int(5)]; builder.fun(chronos_core::symbol::intern("="), __chronos_t2, ) };

        let proof = norm_num(&mut interner, goal);
        assert!(proof.is_ok());
    }

    #[test]
    fn test_norm_num_mul() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let expr = { let __chronos_t3 = &[builder.int(6), builder.int(7)]; builder.mul(__chronos_t3) };
        let goal = { let __chronos_t4 = &[expr, builder.int(42)]; builder.fun(chronos_core::symbol::intern("="), __chronos_t4, ) };

        let proof = norm_num(&mut interner, goal);
        assert!(proof.is_ok());
    }

    #[test]
    fn test_norm_num_pow() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let expr = { let __chronos_t5 = builder.int(2); let __chronos_t6 = builder.int(10); builder.pow(__chronos_t5, __chronos_t6) };
        let goal = { let __chronos_t7 = &[expr, builder.int(1024)]; builder.fun(chronos_core::symbol::intern("="), __chronos_t7, ) };

        let proof = norm_num(&mut interner, goal);
        assert!(proof.is_ok());
    }

    #[test]
    fn test_norm_num_sub() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let expr = { let __chronos_t8 = builder.int(10); let __chronos_t9 = builder.int(3); builder.sub(__chronos_t8, __chronos_t9) };
        let goal = { let __chronos_t10 = &[expr, builder.int(7)]; builder.fun(chronos_core::symbol::intern("="), __chronos_t10, ) };

        let proof = norm_num(&mut interner, goal);
        assert!(proof.is_ok());
    }

    #[test]
    fn test_norm_num_div() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let expr = { let __chronos_t11 = builder.int(20); let __chronos_t12 = builder.int(4); builder.div(__chronos_t11, __chronos_t12) };
        let goal = { let __chronos_t13 = &[expr, builder.int(5)]; builder.fun(chronos_core::symbol::intern("="), __chronos_t13, ) };

        let proof = norm_num(&mut interner, goal);
        assert!(proof.is_ok());
    }

    #[test]
    fn test_norm_num_neg() {
        let mut interner = Interner::new();
        let mut builder = ExprBuilder::new(&mut interner);

        let expr = { let __chronos_t14 = builder.int(5); builder.neg(__chronos_t14) };
        let goal = { let __chronos_t15 = &[expr, builder.int(-5)]; builder.fun(chronos_core::symbol::intern("="), __chronos_t15, ) };

        let proof = norm_num(&mut interner, goal);
        assert!(proof.is_ok());
    }
}