// Polynomial factorization: square-free, Hensel lifting

use super::arithmetic::{Monomial, Polynomial, Coeff};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};

/// Square-free factorization using Yun's algorithm
pub fn square_free_factor(poly: &Polynomial) -> Vec<(Polynomial, u32)> {
    // Yun's algorithm:
    // Input: f ∈ F[x] monic
    // Output: (f₁, f₂, ..., fₖ) where f = f₁ f₂² ... fₖᵏ and each fᵢ square-free

    let mut f = poly.clone();
    // Make monic
    if let Some(lc) = f.leading_coeff() {
        if !lc.is_one() {
            f.mul_scalar(lc.clone());
        }
    }

    // f₁ = f / gcd(f, f')
    let f_prime = derivative(&f);
    let mut gcd = gcd_poly(f.clone(), f_prime);
    let mut w = divide_poly(&f, &gcd);

    let mut factors = Vec::new();
    let mut i = 1;

    while !w.is_zero() {
        let y = gcd_poly(w.clone(), gcd.clone());
        let fac = divide_poly(&w, &y);
        if !fac.is_zero() {
            factors.push((fac, i));
        }
        w = y.clone();
        gcd = divide_poly(&gcd, &y);
        i += 1;
    }

    // Handle remaining gcd (for repeated factors in characteristic p)
    if !gcd.is_zero() {
        let (sub_factors, _) = square_free_factor_recursive(&gcd, i);
        factors.extend(sub_factors);
    }

    factors
}

fn square_free_factor_recursive(_poly: &Polynomial, base_i: u32) -> (Vec<(Polynomial, u32)>, u32) {
    // For fields of characteristic p, need p-th root
    // Placeholder
    (vec![], base_i)
}

/// Derivative of polynomial
fn derivative(poly: &Polynomial) -> Polynomial {
    let mut result = Polynomial::zero(poly.variables.clone());
    for (mono, coeff) in &poly.terms {
        for (i, &exp) in mono.exponents.iter().enumerate() {
            if exp > 0 {
                let mut new_mono = mono.clone();
                new_mono.exponents[i] = exp - 1;
                let new_coeff = coeff.clone() * Coeff::Int(BigInt::from(exp));
                result.terms.insert(new_mono, new_coeff);
            }
        }
    }
    result
}

/// GCD of two polynomials
fn gcd_poly(mut a: Polynomial, mut b: Polynomial) -> Polynomial {
    while !b.is_zero() {
        let (_, rem) = pseudo_div(&a, &b);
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

/// Pseudo-division
fn pseudo_div(a: &Polynomial, b: &Polynomial) -> (Polynomial, Polynomial) {
    let lc_b = b.leading_coeff().unwrap().clone();
    let lm_b = b.leading_monomial().unwrap().clone();
    let deg_b = b.degree();

    let mut r = a.clone();
    let mut q = Polynomial::zero(a.variables.clone());

    while !r.is_zero() && r.degree() >= deg_b {
        let lm_r = r.leading_monomial().unwrap().clone();
        let lc_r = r.leading_coeff().unwrap().clone();

        if lm_b.divides(&lm_r) {
            let m = lm_b.divide(&lm_r).unwrap();
            let c = lc_r / lc_b.clone();
            let m_for_sub = m.clone();
            let c_for_sub = c.clone();

            q.terms.entry(m)
                .and_modify(|c2| *c2 = c2.clone() + c.clone())
                .or_insert(c);

            let mut to_sub = b.clone();
            to_sub.mul_monomial(&m_for_sub);
            to_sub.mul_scalar(c_for_sub);

            r = r - to_sub;
        } else {
            break;
        }
    }

    (q, r)
}

/// Polynomial division (exact)
fn divide_poly(a: &Polynomial, b: &Polynomial) -> Polynomial {
    let (q, r) = pseudo_div(a, b);
    if !r.is_zero() {
        panic!("Non-exact division");
    }
    q
}

/// Hensel lifting for factorization over integers
pub fn hensel_lift(_poly: &Polynomial, _factors_mod_p: &[Polynomial], _prime: &BigInt, _precision: u32) -> Vec<Polynomial> {
    // Lift factors modulo p to modulo p^k
    // Uses Newton iteration
    unimplemented!()
}

/// Berlekamp's algorithm for factorization over finite fields
pub fn berlekamp_factor(_poly: &Polynomial, _prime: &BigInt) -> Vec<Polynomial> {
    // Factor polynomial over F_p
    unimplemented!()
}

/// Cantor-Zassenhaus algorithm
pub fn cantor_zassenhaus(_poly: &Polynomial, _prime: &BigInt) -> Vec<Polynomial> {
    // Probabilistic factorization over finite fields
    unimplemented!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::arithmetic::*;
    use chronos_core::SymbolId;

    #[test]
    fn test_derivative() {
        let x = SymbolId::new(chronos_core::symbol::intern("x"));
        let mut p = Polynomial::new(vec![x]);
        p.terms.insert(Monomial::new(vec![2]), Coeff::Int(BigInt::from(3))); // 3x²

        let d = derivative(&p);
        assert_eq!(d.terms[&Monomial::new(vec![1])], Coeff::Int(BigInt::from(6))); // 6x
    }
}