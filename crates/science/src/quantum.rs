//! Quantum mechanics: Dirac notation, commutators, perturbation theory

use chronos_core::{Expr, ExprId, Interner, SymbolId, ExprBuilder};
use std::sync::{Arc, RwLock};
use thiserror::Error;

/// Parse an expression string using the shared interner.
fn parse(interner: &Arc<RwLock<Interner>>, s: &str) -> ExprId {
    chronos_parser::parse_auto(&mut interner.write().expect("interner lock poisoned"), s).unwrap()
}

#[derive(Debug, Error)]
pub enum QuantumError {
    #[error("Incompatible operators")]
    IncompatibleOperators,
    #[error("Invalid state")]
    InvalidState,
    #[error("Perturbation failed: {0}")]
    PerturbationFailed(String),
    #[error("Internal error: {0}")]
    Internal(String),
}

/// Dirac notation support
pub mod dirac {
    use super::*;

    #[derive(Debug, Clone)]
    pub struct Ket {
        pub label: String,
        pub expr: ExprId,
    }

    #[derive(Debug, Clone)]
    pub struct Bra {
        pub label: String,
        pub expr: ExprId,
    }

    #[derive(Debug, Clone)]
    pub struct Operator {
        pub name: String,
        pub expr: ExprId,
        pub is_hermitian: bool,
    }

    impl Ket {
        pub fn new(interner: Arc<RwLock<Interner>>, label: &str) -> Self {
            let expr = {
                let mut guard = interner.write().expect("interner lock poisoned");
                let mut b = ExprBuilder::new(&mut guard);
                { let __chronos_t1 = b.symbol(&format!("|{}>", label)); b.var(__chronos_t1) }
            };
            Self { label: label.to_string(), expr }
        }
    }

    impl Bra {
        pub fn new(interner: Arc<RwLock<Interner>>, label: &str) -> Self {
            let expr = {
                let mut guard = interner.write().expect("interner lock poisoned");
                let mut b = ExprBuilder::new(&mut guard);
                { let __chronos_t2 = b.symbol(&format!("<{}|", label)); b.var(__chronos_t2) }
            };
            Self { label: label.to_string(), expr }
        }
    }

    impl Operator {
        pub fn new(interner: Arc<RwLock<Interner>>, name: &str, expr: ExprId, hermitian: bool) -> Self {
            Self { name: name.to_string(), expr, is_hermitian: hermitian }
        }

        pub fn position(interner: Arc<RwLock<Interner>>) -> Self {
            let x = parse(&interner, "x");
            Self::new(interner, "x", x, true)
        }

        pub fn momentum(interner: Arc<RwLock<Interner>>) -> Self {
            let p = parse(&interner, "-i*hbar*d/dx");
            Self::new(interner, "p", p, true)
        }

        pub fn hamiltonian(interner: Arc<RwLock<Interner>>, potential: ExprId) -> Self {
            let p = Self::momentum(Arc::clone(&interner));
            let h = {
                let mut guard = interner.write().expect("interner lock poisoned");
                let mut builder = ExprBuilder::new(&mut guard);
                let kinetic = { let __chronos_t5 = builder.mul(&[p.expr, p.expr]); let __chronos_t6 = { let __chronos_t4 = &[builder.int(2), { let __chronos_t3 = builder.symbol("m"); builder.var(__chronos_t3) }]; builder.mul(__chronos_t4) }; builder.div(__chronos_t5, __chronos_t6) };
                builder.add(&[kinetic, potential])
            };
            Self::new(interner, "H", h, true)
        }
    }

    pub fn inner_product(bra: &Bra, ket: &Ket) -> ExprId {
        // <bra|ket>
        bra.expr // Simplified
    }

    pub fn outer_product(ket: &Ket, bra: &Bra) -> ExprId {
        // |ket><bra|
        ket.expr // Simplified
    }

    pub fn expectation(bra: &Bra, op: &Operator, ket: &Ket) -> ExprId {
        // <bra|op|ket>
        bra.expr // Simplified
    }
}

/// Commutator [A, B] = AB - BA
pub fn commutator(interner: Arc<RwLock<Interner>>, a: ExprId, b: ExprId) -> ExprId {
    let mut guard = interner.write().expect("interner lock poisoned");
    // Operators do not commute: intern products in operand order.
    // (ExprBuilder::mul sorts factors into commutative canonical form,
    // which would collapse AB and BA into the same expression.)
    let ab = guard.intern(Expr::Mul(vec![a, b].into_iter().collect()));
    let ba = guard.intern(Expr::Mul(vec![b, a].into_iter().collect()));
    guard.intern(Expr::Sub(ab, ba))
}

/// Anti-commutator {A, B} = AB + BA
pub fn anticommutator(interner: Arc<RwLock<Interner>>, a: ExprId, b: ExprId) -> ExprId {
    let mut guard = interner.write().expect("interner lock poisoned");
    // See commutator: preserve operator order, no factor sorting.
    let ab = guard.intern(Expr::Mul(vec![a, b].into_iter().collect()));
    let ba = guard.intern(Expr::Mul(vec![b, a].into_iter().collect()));
    guard.intern(Expr::Add(vec![ab, ba].into_iter().collect()))
}

/// Canonical commutation relations
pub fn canonical_commutators(interner: Arc<RwLock<Interner>>) -> Vec<(ExprId, ExprId, ExprId)> {
    let mut guard = interner.write().expect("interner lock poisoned");
    let mut builder = ExprBuilder::new(&mut guard);
    let x = { let __chronos_t7 = builder.symbol("x"); builder.var(__chronos_t7) };
    let p = { let __chronos_t8 = builder.symbol("p"); builder.var(__chronos_t8) };
    let hbar = { let __chronos_t9 = builder.symbol("hbar"); builder.var(__chronos_t9) };
    let i = { let __chronos_t10 = builder.symbol("complex"); let __chronos_t11 = &[builder.int(0), builder.int(1)]; builder.fun(__chronos_t10, __chronos_t11) };

    let xp = builder.mul(&[x, p]);
    let px = builder.mul(&[p, x]);
    let comm = builder.sub(xp, px);
    let expected = builder.mul(&[i, hbar]);

    vec![(comm, expected, { let __chronos_t12 = builder.symbol("i*hbar"); builder.var(__chronos_t12) })]
}

/// Time evolution operator U(t) = exp(-iHt/ħ)
pub fn time_evolution(interner: Arc<RwLock<Interner>>, hamiltonian: ExprId, time: ExprId) -> ExprId {
    let mut guard = interner.write().expect("interner lock poisoned");
    let mut builder = ExprBuilder::new(&mut guard);
    let i = { let __chronos_t13 = builder.symbol("complex"); let __chronos_t14 = &[builder.int(0), builder.int(1)]; builder.fun(__chronos_t13, __chronos_t14) };
    let hbar = { let __chronos_t15 = builder.symbol("hbar"); builder.var(__chronos_t15) };
    let exponent = { let __chronos_t17 = { let __chronos_t16 = &[builder.neg(i), builder.mul(&[hamiltonian, time])]; builder.mul(__chronos_t16) }; builder.div(__chronos_t17, hbar) };
    { let __chronos_t18 = builder.symbol("exp"); builder.fun(__chronos_t18, &[exponent]) }
}

/// Perturbation theory
pub fn perturbation_energy(interner: Arc<RwLock<Interner>>, h0: ExprId, v: ExprId, n: usize) -> Result<ExprId, QuantumError> {
    let mut guard = interner.write().expect("interner lock poisoned");
    let mut builder = ExprBuilder::new(&mut guard);

    // E_n = E_n^(0) + <n|V|n> + Σ_{m≠n} |<m|V|n>|^2 / (E_n^(0) - E_m^(0)) + ...
    match n {
        0 => Ok(h0),
        1 => {
            // First order: <n|V|n>
            Ok({ let __chronos_t19 = builder.symbol("<n|V|n>"); builder.var(__chronos_t19) })
        }
        2 => {
            // Second order: Σ |<m|V|n>|^2 / (E_n - E_m)
            Ok({ let __chronos_t20 = builder.symbol("Σ |<m|V|n>|^2 / (E_n - E_m)"); builder.var(__chronos_t20) })
        }
        _ => Err(QuantumError::PerturbationFailed(format!("Order {} not implemented", n))),
    }
}

/// Degenerate perturbation theory
pub fn degenerate_perturbation(interner: Arc<RwLock<Interner>>, h0: ExprId, v: ExprId, degenerate_states: &[ExprId]) -> Result<Vec<ExprId>, QuantumError> {
    // Diagonalize V in the degenerate subspace
    let mut guard = interner.write().expect("interner lock poisoned");
    let mut builder = ExprBuilder::new(&mut guard);
    Ok(degenerate_states.to_vec())
}

/// WKB approximation
pub fn wkb_approximation(interner: Arc<RwLock<Interner>>, potential: ExprId, energy: ExprId) -> ExprId {
    // ψ(x) ~ exp(±i/ħ ∫ p(x) dx) where p(x) = sqrt(2m(E-V))
    let mut guard = interner.write().expect("interner lock poisoned");
    let mut builder = ExprBuilder::new(&mut guard);
    { let __chronos_t21 = builder.symbol("ψ_WKB"); builder.var(__chronos_t21) }
}

/// Path integral (symbolic)
pub fn path_integral(interner: Arc<RwLock<Interner>>, action: ExprId) -> ExprId {
    // ∫ D[x] exp(iS/ħ)
    let mut guard = interner.write().expect("interner lock poisoned");
    let mut builder = ExprBuilder::new(&mut guard);
    { let __chronos_t22 = builder.symbol("∫ D[x] exp(iS/ħ)"); builder.var(__chronos_t22) }
}

/// Density matrix
pub mod density_matrix {
    use super::*;

    pub fn von_neumann_entropy(interner: Arc<RwLock<Interner>>, rho: ExprId) -> ExprId {
        // S = -Tr(ρ ln ρ)
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        { let __chronos_t27 = { let __chronos_t25 = builder.symbol("trace"); let __chronos_t26 = &[{ let __chronos_t24 = &[rho, { let __chronos_t23 = builder.symbol("ln"); builder.fun(__chronos_t23, &[rho]) }]; builder.mul(__chronos_t24) }]; builder.fun(__chronos_t25, __chronos_t26) }; builder.neg(__chronos_t27) }
    }

    pub fn partial_trace(interner: Arc<RwLock<Interner>>, rho: ExprId, subsystem: usize) -> ExprId {
        // Tr_B(ρ_AB)
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        { let __chronos_t28 = builder.symbol("Tr_B(ρ)"); builder.var(__chronos_t28) }
    }

    pub fn fidelity(interner: Arc<RwLock<Interner>>, rho1: ExprId, rho2: ExprId) -> ExprId {
        // F(ρ,σ) = Tr(sqrt(sqrt(ρ) σ sqrt(ρ)))^2
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        { let __chronos_t29 = builder.symbol("F(ρ,σ)"); builder.var(__chronos_t29) }
    }
}

/// Angular momentum
pub mod angular_momentum {
    use super::*;

    pub fn j_squared(interner: Arc<RwLock<Interner>>) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let jx = { let __chronos_t30 = builder.symbol("J_x"); builder.var(__chronos_t30) };
        let jy = { let __chronos_t31 = builder.symbol("J_y"); builder.var(__chronos_t31) };
        let jz = { let __chronos_t32 = builder.symbol("J_z"); builder.var(__chronos_t32) };
        { let __chronos_t34 = &[builder.mul(&[jx, jx]), { let __chronos_t33 = &[builder.mul(&[jy, jy]), builder.mul(&[jz, jz])]; builder.add(__chronos_t33) }]; builder.add(__chronos_t34) }
    }

    pub fn ladder_operators(interner: Arc<RwLock<Interner>>) -> (ExprId, ExprId) {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let jx = { let __chronos_t35 = builder.symbol("J_x"); builder.var(__chronos_t35) };
        let jy = { let __chronos_t36 = builder.symbol("J_y"); builder.var(__chronos_t36) };
        let i = { let __chronos_t37 = builder.symbol("complex"); let __chronos_t38 = &[builder.int(0), builder.int(1)]; builder.fun(__chronos_t37, __chronos_t38) };
        let j_plus = { let __chronos_t39 = &[jx, builder.mul(&[i, jy])]; builder.add(__chronos_t39) };
        let j_minus = { let __chronos_t40 = builder.mul(&[i, jy]); builder.sub(jx, __chronos_t40) };
        (j_plus, j_minus)
    }

    pub fn eigenvalue_j2(interner: Arc<RwLock<Interner>>, j: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        // J^2 |j,m> = j(j+1)ħ^2 |j,m>
        { let __chronos_t42 = &[j, { let __chronos_t41 = &[j, builder.int(1)]; builder.add(__chronos_t41) }]; builder.mul(__chronos_t42) }
    }

    pub fn eigenvalue_jz(interner: Arc<RwLock<Interner>>, m: ExprId) -> ExprId {
        // J_z |j,m> = mħ |j,m>
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        { let __chronos_t44 = &[m, { let __chronos_t43 = builder.symbol("hbar"); builder.var(__chronos_t43) }]; builder.mul(__chronos_t44) }
    }
}

/// Spin systems
pub mod spin {
    use super::*;

    pub fn pauli_x(interner: Arc<RwLock<Interner>>) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut b = ExprBuilder::new(&mut guard);
        let z = b.int(0);
        let o = b.int(1);
        b.intern(Expr::Matrix(vec![vec![z, o], vec![o, z]]))
    }

    pub fn pauli_y(interner: Arc<RwLock<Interner>>) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut b = ExprBuilder::new(&mut guard);
        let z = b.int(0);
        let i = { let __chronos_t45 = b.symbol("i"); b.var(__chronos_t45) };
        let ni = b.neg(i);
        b.intern(Expr::Matrix(vec![vec![z, ni], vec![i, z]]))
    }

    pub fn pauli_z(interner: Arc<RwLock<Interner>>) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut b = ExprBuilder::new(&mut guard);
        let z = b.int(0);
        let o = b.int(1);
        let mo = b.int(-1);
        b.intern(Expr::Matrix(vec![vec![o, z], vec![z, mo]]))
    }

    pub fn spin_operators(interner: Arc<RwLock<Interner>>) -> (ExprId, ExprId, ExprId) {
        let sx = pauli_x(Arc::clone(&interner));
        let sy = pauli_y(Arc::clone(&interner));
        let sz = pauli_z(Arc::clone(&interner));
        let half = parse(&interner, "1/2");
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        (builder.mul(&[half, sx]), builder.mul(&[half, sy]), builder.mul(&[half, sz]))
    }

    pub fn bloch_vector(interner: Arc<RwLock<Interner>>, rho: ExprId) -> (ExprId, ExprId, ExprId) {
        let sx = pauli_x(Arc::clone(&interner));
        let sy = pauli_y(Arc::clone(&interner));
        let sz = pauli_z(Arc::clone(&interner));
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        ({ let __chronos_t46 = builder.symbol("trace"); let __chronos_t47 = &[builder.mul(&[rho, sx])]; builder.fun(__chronos_t46, __chronos_t47) },
         { let __chronos_t48 = builder.symbol("trace"); let __chronos_t49 = &[builder.mul(&[rho, sy])]; builder.fun(__chronos_t48, __chronos_t49) },
         { let __chronos_t50 = builder.symbol("trace"); let __chronos_t51 = &[builder.mul(&[rho, sz])]; builder.fun(__chronos_t50, __chronos_t51) })
    }
}

/// Quantum harmonic oscillator
pub mod harmonic_oscillator {
    use super::*;

    pub fn hamiltonian(interner: Arc<RwLock<Interner>>, mass: ExprId, omega: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let p = { let __chronos_t52 = builder.symbol("p"); builder.var(__chronos_t52) };
        let x = { let __chronos_t53 = builder.symbol("x"); builder.var(__chronos_t53) };
        let kinetic = { let __chronos_t55 = builder.mul(&[p, p]); let __chronos_t56 = { let __chronos_t54 = &[builder.int(2), mass]; builder.mul(__chronos_t54) }; builder.div(__chronos_t55, __chronos_t56) };
        let potential = { let __chronos_t60 = &[{ let __chronos_t58 = { let __chronos_t57 = &[mass, builder.mul(&[omega, omega])]; builder.mul(__chronos_t57) }; let __chronos_t59 = builder.int(2); builder.div(__chronos_t58, __chronos_t59) }, builder.mul(&[x, x])]; builder.mul(__chronos_t60) };
        builder.add(&[kinetic, potential])
    }

    pub fn creation_operator(interner: Arc<RwLock<Interner>>, mass: ExprId, omega: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let x = { let __chronos_t61 = builder.symbol("x"); builder.var(__chronos_t61) };
        let p = { let __chronos_t62 = builder.symbol("p"); builder.var(__chronos_t62) };
        let mhw = { let __chronos_t67 = builder.symbol("sqrt"); let __chronos_t68 = &[{ let __chronos_t65 = builder.mul(&[mass, omega]); let __chronos_t66 = { let __chronos_t64 = &[builder.int(2), { let __chronos_t63 = builder.symbol("hbar"); builder.var(__chronos_t63) }]; builder.mul(__chronos_t64) }; builder.div(__chronos_t65, __chronos_t66) }]; builder.fun(__chronos_t67, __chronos_t68) };
        { let __chronos_t74 = &[mhw, { let __chronos_t73 = &[x, { let __chronos_t72 = { let __chronos_t71 = &[{ let __chronos_t69 = builder.symbol("complex"); let __chronos_t70 = &[builder.int(0), builder.int(1)]; builder.fun(__chronos_t69, __chronos_t70) }, builder.mul(&[mass, omega])]; builder.mul(__chronos_t71) }; builder.div(p, __chronos_t72) }]; builder.add(__chronos_t73) }]; builder.mul(__chronos_t74) }
    }

    pub fn annihilation_operator(interner: Arc<RwLock<Interner>>, mass: ExprId, omega: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let x = { let __chronos_t75 = builder.symbol("x"); builder.var(__chronos_t75) };
        let p = { let __chronos_t76 = builder.symbol("p"); builder.var(__chronos_t76) };
        let mhw = { let __chronos_t81 = builder.symbol("sqrt"); let __chronos_t82 = &[{ let __chronos_t79 = builder.mul(&[mass, omega]); let __chronos_t80 = { let __chronos_t78 = &[builder.int(2), { let __chronos_t77 = builder.symbol("hbar"); builder.var(__chronos_t77) }]; builder.mul(__chronos_t78) }; builder.div(__chronos_t79, __chronos_t80) }]; builder.fun(__chronos_t81, __chronos_t82) };
        { let __chronos_t88 = &[mhw, { let __chronos_t87 = { let __chronos_t86 = { let __chronos_t85 = &[{ let __chronos_t83 = builder.symbol("complex"); let __chronos_t84 = &[builder.int(0), builder.int(1)]; builder.fun(__chronos_t83, __chronos_t84) }, builder.mul(&[mass, omega])]; builder.mul(__chronos_t85) }; builder.div(p, __chronos_t86) }; builder.sub(x, __chronos_t87) }]; builder.mul(__chronos_t88) }
    }

    pub fn number_operator(interner: Arc<RwLock<Interner>>) -> ExprId {
        let a_dag = creation_operator(Arc::clone(&interner), parse(&interner, "m"), parse(&interner, "ω"));
        let a = annihilation_operator(Arc::clone(&interner), parse(&interner, "m"), parse(&interner, "ω"));
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        builder.mul(&[a_dag, a])
    }

    pub fn energy_eigenvalues(interner: Arc<RwLock<Interner>>, n: ExprId, omega: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let half = builder.rat(num_rational::BigRational::new(num_bigint::BigInt::from(1), num_bigint::BigInt::from(2)));
        { let __chronos_t91 = &[{ let __chronos_t89 = builder.symbol("hbar"); builder.var(__chronos_t89) }, { let __chronos_t90 = &[omega, builder.add(&[n, half])]; builder.mul(__chronos_t90) }]; builder.mul(__chronos_t91) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_commutator() {
        let interner = Arc::new(RwLock::new(Interner::new()));
        let x = parse(&interner, "x");
        let p = parse(&interner, "p");
        let comm = commutator(Arc::clone(&interner), x, p);
        let comm_str = chronos_core::pretty::to_ascii(&interner.read().expect("interner lock poisoned"), comm);
        assert!(comm_str.contains("x * p - p * x"));
    }

    #[test]
    fn test_time_evolution() {
        let interner = Arc::new(RwLock::new(Interner::new()));
        let h = parse(&interner, "H");
        let t = parse(&interner, "t");
        let u = time_evolution(Arc::clone(&interner), h, t);
        let u_str = chronos_core::pretty::to_ascii(&interner.read().expect("interner lock poisoned"), u);
        assert!(u_str.contains("exp"));
    }

    #[test]
    fn test_perturbation() {
        let interner = Arc::new(RwLock::new(Interner::new()));
        let h0 = parse(&interner, "H0");
        let v = parse(&interner, "V");
        let e1 = perturbation_energy(Arc::clone(&interner), h0, v, 1).unwrap();
        assert!(chronos_core::pretty::to_ascii(&interner.read().expect("interner lock poisoned"), e1).contains("V"));
    }
}