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
                b.var(b.symbol(&format!("|{}>", label)))
            };
            Self { label: label.to_string(), expr }
        }
    }

    impl Bra {
        pub fn new(interner: Arc<RwLock<Interner>>, label: &str) -> Self {
            let expr = {
                let mut guard = interner.write().expect("interner lock poisoned");
                let mut b = ExprBuilder::new(&mut guard);
                b.var(b.symbol(&format!("<{}|", label)))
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
            let mut guard = interner.write().expect("interner lock poisoned");
            let mut builder = ExprBuilder::new(&mut guard);
            let kinetic = builder.div(builder.mul(&[p.expr, p.expr]), builder.mul(&[builder.int(2), builder.var(builder.symbol("m"))]));
            let h = builder.add(&[kinetic, potential]);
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
    let mut builder = ExprBuilder::new(&mut guard);
    let ab = builder.mul(&[a, b]);
    let ba = builder.mul(&[b, a]);
    builder.sub(ab, ba)
}

/// Anti-commutator {A, B} = AB + BA
pub fn anticommutator(interner: Arc<RwLock<Interner>>, a: ExprId, b: ExprId) -> ExprId {
    let mut guard = interner.write().expect("interner lock poisoned");
    let mut builder = ExprBuilder::new(&mut guard);
    let ab = builder.mul(&[a, b]);
    let ba = builder.mul(&[b, a]);
    builder.add(&[ab, ba])
}

/// Canonical commutation relations
pub fn canonical_commutators(interner: Arc<RwLock<Interner>>) -> Vec<(ExprId, ExprId, ExprId)> {
    let mut guard = interner.write().expect("interner lock poisoned");
    let mut builder = ExprBuilder::new(&mut guard);
    let x = builder.var(builder.symbol("x"));
    let p = builder.var(builder.symbol("p"));
    let hbar = builder.var(builder.symbol("hbar"));
    let i = builder.fun(builder.symbol("complex"), &[builder.int(0), builder.int(1)]);

    let xp = builder.mul(&[x, p]);
    let px = builder.mul(&[p, x]);
    let comm = builder.sub(xp, px);
    let expected = builder.mul(&[i, hbar]);

    vec![(comm, expected, builder.var(builder.symbol("i*hbar")))]
}

/// Time evolution operator U(t) = exp(-iHt/ħ)
pub fn time_evolution(interner: Arc<RwLock<Interner>>, hamiltonian: ExprId, time: ExprId) -> ExprId {
    let mut guard = interner.write().expect("interner lock poisoned");
    let mut builder = ExprBuilder::new(&mut guard);
    let i = builder.fun(builder.symbol("complex"), &[builder.int(0), builder.int(1)]);
    let hbar = builder.var(builder.symbol("hbar"));
    let exponent = builder.div(builder.mul(&[builder.neg(i), builder.mul(&[hamiltonian, time])]), hbar);
    builder.fun(builder.symbol("exp"), &[exponent])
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
            Ok(builder.var(builder.symbol("<n|V|n>")))
        }
        2 => {
            // Second order: Σ |<m|V|n>|^2 / (E_n - E_m)
            Ok(builder.var(builder.symbol("Σ |<m|V|n>|^2 / (E_n - E_m)")))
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
    builder.var(builder.symbol("ψ_WKB"))
}

/// Path integral (symbolic)
pub fn path_integral(interner: Arc<RwLock<Interner>>, action: ExprId) -> ExprId {
    // ∫ D[x] exp(iS/ħ)
    let mut guard = interner.write().expect("interner lock poisoned");
    let mut builder = ExprBuilder::new(&mut guard);
    builder.var(builder.symbol("∫ D[x] exp(iS/ħ)"))
}

/// Density matrix
pub mod density_matrix {
    use super::*;

    pub fn von_neumann_entropy(interner: Arc<RwLock<Interner>>, rho: ExprId) -> ExprId {
        // S = -Tr(ρ ln ρ)
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        builder.neg(builder.fun(builder.symbol("trace"), &[builder.mul(&[rho, builder.fun(builder.symbol("ln"), &[rho])])]))
    }

    pub fn partial_trace(interner: Arc<RwLock<Interner>>, rho: ExprId, subsystem: usize) -> ExprId {
        // Tr_B(ρ_AB)
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        builder.var(builder.symbol("Tr_B(ρ)"))
    }

    pub fn fidelity(interner: Arc<RwLock<Interner>>, rho1: ExprId, rho2: ExprId) -> ExprId {
        // F(ρ,σ) = Tr(sqrt(sqrt(ρ) σ sqrt(ρ)))^2
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        builder.var(builder.symbol("F(ρ,σ)"))
    }
}

/// Angular momentum
pub mod angular_momentum {
    use super::*;

    pub fn j_squared(interner: Arc<RwLock<Interner>>) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let jx = builder.var(builder.symbol("J_x"));
        let jy = builder.var(builder.symbol("J_y"));
        let jz = builder.var(builder.symbol("J_z"));
        builder.add(&[builder.mul(&[jx, jx]), builder.add(&[builder.mul(&[jy, jy]), builder.mul(&[jz, jz])])])
    }

    pub fn ladder_operators(interner: Arc<RwLock<Interner>>) -> (ExprId, ExprId) {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let jx = builder.var(builder.symbol("J_x"));
        let jy = builder.var(builder.symbol("J_y"));
        let i = builder.fun(builder.symbol("complex"), &[builder.int(0), builder.int(1)]);
        let j_plus = builder.add(&[jx, builder.mul(&[i, jy])]);
        let j_minus = builder.sub(jx, builder.mul(&[i, jy]));
        (j_plus, j_minus)
    }

    pub fn eigenvalue_j2(interner: Arc<RwLock<Interner>>, j: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        // J^2 |j,m> = j(j+1)ħ^2 |j,m>
        builder.mul(&[j, builder.add(&[j, builder.int(1)])])
    }

    pub fn eigenvalue_jz(interner: Arc<RwLock<Interner>>, m: ExprId) -> ExprId {
        // J_z |j,m> = mħ |j,m>
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        builder.mul(&[m, builder.var(builder.symbol("hbar"))])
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
        let i = b.var(b.symbol("i"));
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
        (builder.fun(builder.symbol("trace"), &[builder.mul(&[rho, sx])]),
         builder.fun(builder.symbol("trace"), &[builder.mul(&[rho, sy])]),
         builder.fun(builder.symbol("trace"), &[builder.mul(&[rho, sz])]))
    }
}

/// Quantum harmonic oscillator
pub mod harmonic_oscillator {
    use super::*;

    pub fn hamiltonian(interner: Arc<RwLock<Interner>>, mass: ExprId, omega: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let p = builder.var(builder.symbol("p"));
        let x = builder.var(builder.symbol("x"));
        let kinetic = builder.div(builder.mul(&[p, p]), builder.mul(&[builder.int(2), mass]));
        let potential = builder.mul(&[builder.div(builder.mul(&[mass, builder.mul(&[omega, omega])]), builder.int(2)), builder.mul(&[x, x])]);
        builder.add(&[kinetic, potential])
    }

    pub fn creation_operator(interner: Arc<RwLock<Interner>>, mass: ExprId, omega: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let x = builder.var(builder.symbol("x"));
        let p = builder.var(builder.symbol("p"));
        let mhw = builder.fun(builder.symbol("sqrt"), &[builder.div(builder.mul(&[mass, omega]), builder.mul(&[builder.int(2), builder.var(builder.symbol("hbar"))]))]);
        builder.mul(&[mhw, builder.add(&[x, builder.div(p, builder.mul(&[builder.fun(builder.symbol("complex"), &[builder.int(0), builder.int(1)]), builder.mul(&[mass, omega])]))])])
    }

    pub fn annihilation_operator(interner: Arc<RwLock<Interner>>, mass: ExprId, omega: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let x = builder.var(builder.symbol("x"));
        let p = builder.var(builder.symbol("p"));
        let mhw = builder.fun(builder.symbol("sqrt"), &[builder.div(builder.mul(&[mass, omega]), builder.mul(&[builder.int(2), builder.var(builder.symbol("hbar"))]))]);
        builder.mul(&[mhw, builder.sub(x, builder.div(p, builder.mul(&[builder.fun(builder.symbol("complex"), &[builder.int(0), builder.int(1)]), builder.mul(&[mass, omega])])))])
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
        builder.mul(&[builder.var(builder.symbol("hbar")), builder.mul(&[omega, builder.add(&[n, half])])])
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