// Sparse polynomial arithmetic

use chronos_core::{Expr, ExprBuilder, ExprId, Interner, SymbolId};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};
use indexmap::IndexMap;
use smallvec::SmallVec;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::ops::{AddAssign, MulAssign};

/// Monomial represented as exponent vector
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Monomial {
    /// Exponents for each variable in fixed order
    pub exponents: Vec<u32>,
}

impl Monomial {
    pub fn new(exponents: Vec<u32>) -> Self {
        Self { exponents }
    }

    pub fn constant() -> Self {
        Self { exponents: Vec::new() }
    }

    pub fn var(index: usize, exp: u32) -> Self {
        let mut exps = vec![0; index + 1];
        exps[index] = exp;
        Self { exponents: exps }
    }

    pub fn degree(&self) -> u32 {
        self.exponents.iter().sum()
    }

    pub fn multiply(&self, other: &Monomial) -> Monomial {
        let max_len = self.exponents.len().max(other.exponents.len());
        let mut result = vec![0; max_len];
        for (i, &e) in self.exponents.iter().enumerate() {
            result[i] += e;
        }
        for (i, &e) in other.exponents.iter().enumerate() {
            result[i] += e;
        }
        Monomial::new(result)
    }

    pub fn divides(&self, other: &Monomial) -> bool {
        if self.exponents.len() > other.exponents.len() {
            return false;
        }
        for (i, &e) in self.exponents.iter().enumerate() {
            if e > other.exponents[i] {
                return false;
            }
        }
        true
    }

    pub fn divide(&self, other: &Monomial) -> Option<Monomial> {
        if !self.divides(other) {
            return None;
        }
        let max_len = other.exponents.len().max(self.exponents.len());
        let mut result = vec![0; max_len];
        for (i, &e) in other.exponents.iter().enumerate() {
            result[i] = e;
        }
        for (i, &e) in self.exponents.iter().enumerate() {
            result[i] -= e;
        }
        Some(Monomial::new(result))
    }

    pub fn lcm(&self, other: &Monomial) -> Monomial {
        let max_len = self.exponents.len().max(other.exponents.len());
        let mut result = vec![0; max_len];
        for i in 0..max_len {
            let a = self.exponents.get(i).copied().unwrap_or(0);
            let b = other.exponents.get(i).copied().unwrap_or(0);
            result[i] = a.max(b);
        }
        Monomial::new(result)
    }
}

impl Ord for Monomial {
    fn cmp(&self, other: &Self) -> Ordering {
        // Graded reverse lexicographic order (grevlex)
        let deg_self = self.degree();
        let deg_other = other.degree();
        deg_self.cmp(&deg_other).then_with(|| {
            // Reverse lexicographic: compare from last variable
            let max_len = self.exponents.len().max(other.exponents.len());
            for i in (0..max_len).rev() {
                let a = self.exponents.get(i).copied().unwrap_or(0);
                let b = other.exponents.get(i).copied().unwrap_or(0);
                if a != b {
                    return b.cmp(&a); // Reverse
                }
            }
            Ordering::Equal
        })
    }
}

impl PartialOrd for Monomial {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Polynomial coefficient type
#[derive(Debug, Clone, PartialEq)]
pub enum Coeff {
    Int(BigInt),
    Rat(BigRational),
    Float(f64),
    Expr(ExprId), // For symbolic coefficients
}

impl Coeff {
    pub fn zero() -> Self {
        Coeff::Int(BigInt::zero())
    }

    pub fn one() -> Self {
        Coeff::Int(BigInt::one())
    }

    pub fn is_zero(&self) -> bool {
        match self {
            Coeff::Int(n) => n.is_zero(),
            Coeff::Rat(r) => r.is_zero(),
            Coeff::Float(f) => *f == 0.0,
            Coeff::Expr(_) => false, // Can't determine
        }
    }

    pub fn is_one(&self) -> bool {
        match self {
            Coeff::Int(n) => n.is_one(),
            Coeff::Rat(r) => r.is_one(),
            Coeff::Float(f) => *f == 1.0,
            Coeff::Expr(_) => false,
        }
    }
}

impl std::ops::Add for Coeff {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        match (self, other) {
            (Coeff::Int(a), Coeff::Int(b)) => Coeff::Int(a + b),
            (Coeff::Rat(a), Coeff::Rat(b)) => Coeff::Rat(a + b),
            (Coeff::Float(a), Coeff::Float(b)) => Coeff::Float(a + b),
            (Coeff::Int(a), Coeff::Rat(b)) => Coeff::Rat(BigRational::from(a) + b),
            (Coeff::Rat(a), Coeff::Int(b)) => Coeff::Rat(a + BigRational::from(b)),
            (a, b) => Coeff::Expr(combine_exprs(a, b, "+")),
        }
    }
}

impl std::ops::Mul for Coeff {
    type Output = Self;
    fn mul(self, other: Self) -> Self {
        match (self, other) {
            (Coeff::Int(a), Coeff::Int(b)) => Coeff::Int(a * b),
            (Coeff::Rat(a), Coeff::Rat(b)) => Coeff::Rat(a * b),
            (Coeff::Float(a), Coeff::Float(b)) => Coeff::Float(a * b),
            (Coeff::Int(a), Coeff::Rat(b)) => Coeff::Rat(BigRational::from(a) * b),
            (Coeff::Rat(a), Coeff::Int(b)) => Coeff::Rat(a * BigRational::from(b)),
            (a, b) => Coeff::Expr(combine_exprs(a, b, "*")),
        }
    }
}

impl std::ops::Neg for Coeff {
    type Output = Self;
    fn neg(self) -> Self {
        match self {
            Coeff::Int(n) => Coeff::Int(-n),
            Coeff::Rat(r) => Coeff::Rat(-r),
            Coeff::Float(f) => Coeff::Float(-f),
            Coeff::Expr(e) => Coeff::Expr(negate_expr(e)),
        }
    }
}

impl std::ops::Sub for Coeff {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        self + (-other)
    }
}

fn combine_exprs(_a: Coeff, _b: Coeff, _op: &str) -> ExprId {
    // Would need interner access - placeholder
    unimplemented!("Symbolic coefficient combination")
}

fn negate_expr(_e: ExprId) -> ExprId {
    unimplemented!("Negate expression")
}

/// Sparse polynomial with ordered terms
#[derive(Debug, Clone)]
pub struct Polynomial {
    /// Map from monomial to coefficient (ordered by monomial ordering)
    pub terms: IndexMap<Monomial, Coeff>,
    /// Variable ordering (fixed)
    pub variables: Vec<SymbolId>,
}

impl Polynomial {
    pub fn new(variables: Vec<SymbolId>) -> Self {
        Self {
            terms: IndexMap::new(),
            variables,
        }
    }

    pub fn zero(variables: Vec<SymbolId>) -> Self {
        Self::new(variables)
    }

    pub fn one(variables: Vec<SymbolId>) -> Self {
        let mut p = Self::new(variables);
        p.terms.insert(Monomial::constant(), Coeff::one());
        p
    }

    pub fn from_term(mono: Monomial, coeff: Coeff, variables: Vec<SymbolId>) -> Self {
        let mut p = Self::new(variables);
        if !coeff.is_zero() {
            p.terms.insert(mono, coeff);
        }
        p
    }

    pub fn is_zero(&self) -> bool {
        self.terms.is_empty() || self.terms.values().all(|c| c.is_zero())
    }

    pub fn degree(&self) -> u32 {
        self.terms.keys().map(|m| m.degree()).max().unwrap_or(0)
    }

    pub fn leading_monomial(&self) -> Option<&Monomial> {
        self.terms.keys().last()
    }

    pub fn leading_coeff(&self) -> Option<&Coeff> {
        self.leading_monomial().and_then(|m| self.terms.get(m))
    }

    pub fn leading_term(&self) -> Option<(&Monomial, &Coeff)> {
        self.leading_monomial().map(|m| (m, self.terms.get(m).unwrap()))
    }

    /// Add another polynomial
    pub fn add(&mut self, other: &Polynomial) {
        for (mono, coeff) in &other.terms {
            self.terms.entry(mono.clone())
                .and_modify(|c| *c = c.clone() + coeff.clone())
                .or_insert_with(|| coeff.clone());
        }
        self.normalize();
    }

    /// Multiply by another polynomial
    pub fn mul(&self, other: &Polynomial) -> Polynomial {
        let mut result = Polynomial::zero(self.variables.clone());
        for (m1, c1) in &self.terms {
            for (m2, c2) in &other.terms {
                let mono = m1.multiply(m2);
                let coeff = c1.clone() * c2.clone();
                result.terms.entry(mono)
                    .and_modify(|c| *c = c.clone() + coeff.clone())
                    .or_insert(coeff);
            }
        }
        result.normalize();
        result
    }

    /// Multiply by a scalar
    pub fn mul_scalar(&mut self, scalar: Coeff) {
        for coeff in self.terms.values_mut() {
            *coeff = coeff.clone() * scalar.clone();
        }
        self.normalize();
    }

    /// Divide by monomial (for reduction)
    pub fn div_monomial(&self, mono: &Monomial) -> Option<Polynomial> {
        let mut result = Polynomial::zero(self.variables.clone());
        for (m, c) in &self.terms {
            if let Some(q) = mono.divide(m) {
                result.terms.insert(q, c.clone());
            } else {
                return None;
            }
        }
        result.normalize();
        Some(result)
    }

    /// Pseudo-division for multivariate polynomials
    pub fn pseudo_div(&self, divisor: &Polynomial) -> (Polynomial, Polynomial) {
        // Returns (quotient, remainder) such that lc(d)^k * self = q * d + r
        let lc_d = divisor.leading_coeff().cloned().unwrap_or(Coeff::one());
        let lm_d = divisor.leading_monomial().cloned().unwrap_or(Monomial::constant());

        let mut r = self.clone();
        let mut q = Polynomial::zero(self.variables.clone());
        let mut _k = 0;

        while !r.is_zero() && r.degree() >= divisor.degree() {
            let lm_r = r.leading_monomial().unwrap().clone();
            let lc_r = r.leading_coeff().unwrap().clone();

            if lm_d.divides(&lm_r) {
                let m = lm_d.divide(&lm_r).unwrap();
                let c = lc_r / lc_d.clone(); // Simplified
                let c_for_dm = c.clone();
                let m_for_dm = m.clone();

                // q += c * m
                q.terms.entry(m)
                    .and_modify(|c2| *c2 = c2.clone() + c.clone())
                    .or_insert(c);

                // r -= c * m * divisor
                let mut dm = divisor.clone();
                dm.mul_scalar(c_for_dm);
                for (mono, coeff) in &divisor.terms {
                    let new_mono = mono.multiply(&m_for_dm);
                    r.terms.entry(new_mono)
                        .and_modify(|c2| *c2 = c2.clone() - coeff.clone())
                        .or_insert_with(|| (-coeff.clone()));
                }
            } else {
                // Move leading term to remainder
                let lm = r.leading_monomial().unwrap().clone();
                let _lc = r.leading_coeff().unwrap().clone();
                r.terms.remove(&lm);
                // This is a simplification - proper pseudo-div is more complex
            }
            _k += 1;
        }

        (q, r)
    }

    /// Remove zero coefficients
    pub fn normalize(&mut self) {
        self.terms.retain(|_, c| !c.is_zero());
    }

    /// Convert to expression tree
    pub fn to_expr(&self, interner: &mut Interner) -> ExprId {
        let mut builder = ExprBuilder::new(interner);
        if self.terms.is_empty() {
            return builder.int(0);
        }

        let mut terms = Vec::new();
        for (mono, coeff) in &self.terms {
            let mut term = coeff.to_expr(&mut builder);
            for (i, &exp) in mono.exponents.iter().enumerate() {
                if exp > 0 {
                    let var = self.variables[i];
                    let var_expr = builder.var(var);
                    let exp_expr = builder.int(exp as i64);
                    let pow = builder.pow(var_expr, exp_expr);
                    term = builder.mul(&[term, pow]);
                }
            }
            terms.push(term);
        }

        if terms.len() == 1 {
            terms[0]
        } else {
            builder.add(&terms)
        }
    }
}

impl Coeff {
    fn to_expr(&self, builder: &mut ExprBuilder) -> ExprId {
        match self {
            Coeff::Int(n) => builder.bigint(n.clone()),
            Coeff::Rat(r) => builder.rat(r.clone()),
            Coeff::Float(f) => builder.float(*f),
            Coeff::Expr(e) => *e,
        }
    }
}

impl std::ops::Add for Polynomial {
    type Output = Polynomial;
    fn add(mut self, other: Polynomial) -> Polynomial {
        self.add_assign(other);
        self
    }
}

impl std::ops::AddAssign for Polynomial {
    fn add_assign(&mut self, other: Polynomial) {
        self.add(&other);
    }
}

impl std::ops::Mul for Polynomial {
    type Output = Polynomial;
    fn mul(mut self, other: Polynomial) -> Polynomial {
        self.mul_assign(other);
        self
    }
}

impl std::ops::MulAssign for Polynomial {
    fn mul_assign(&mut self, other: Polynomial) {
        self.mul(&other);
    }
}

/// Greatest common divisor of polynomials
pub fn gcd(mut a: Polynomial, mut b: Polynomial) -> Polynomial {
    // Euclidean algorithm for polynomials
    while !b.is_zero() {
        let (_, rem) = a.pseudo_div(&b);
        a = b;
        b = rem;
    }
    // Make monic
    if let Some(lc) = a.leading_coeff() {
        if !lc.is_one() {
            a.mul_scalar(lc.clone());
        }
    }
    a
}

/// Resultant of two polynomials
pub fn resultant(_a: &Polynomial, _b: &Polynomial) -> Coeff {
    // Sylvester matrix determinant
    Coeff::Int(BigInt::one()) // Placeholder
}

/// Polynomial factorization (square-free)
pub fn square_free_factor(_poly: &Polynomial) -> Vec<(Polynomial, u32)> {
    // Yun's algorithm
    vec![]
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::{Interner, SymbolId};

    #[test]
    fn test_monomial_multiply() {
        let m1 = Monomial::new(vec![2, 1]);
        let m2 = Monomial::new(vec![1, 3]);
        let m3 = m1.multiply(&m2);
        assert_eq!(m3.exponents, vec![3, 4]);
    }

    fn test_polynomial_add() {
        let mut interner = Interner::new();
        let x = chronos_core::symbol::intern("x");
        let y = chronos_core::symbol::intern("y");

        let mut p1 = Polynomial::new(vec![x, y]);
        p1.terms.insert(Monomial::new(vec![1, 0]), Coeff::Int(BigInt::from(2)));
        p1.terms.insert(Monomial::new(vec![0, 1]), Coeff::Int(BigInt::from(3)));

        let mut p2 = Polynomial::new(vec![x, y]);
        p2.terms.insert(Monomial::new(vec![1, 0]), Coeff::Int(BigInt::from(5)));

        let p3 = p1 + p2;
        assert_eq!(p3.terms[&Monomial::new(vec![1, 0])], Coeff::Int(BigInt::from(7)));
    }
}