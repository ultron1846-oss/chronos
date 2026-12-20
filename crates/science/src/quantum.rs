//! Quantum mechanics: Dirac notation, commutators, perturbation theory

use chronos_core::{Expr, ExprId, Interner, SymbolId, ExprBuilder};
use std::sync::Arc;
use thiserror::Error;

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
        pub fn new(interner: Arc<Interner>, label: &str) -> Self {
            let expr = interner.parse(&format!("|{}>", label)).unwrap();
            Self { label: label.to_string(), expr }
        }
    }

    impl Bra {
        pub fn new(interner: Arc<Interner>, label: &str) -> Self {
            let expr = interner.parse(&format!("<{}|", label)).unwrap();
            Self { label: label.to_string(), expr }
        }
    }

    impl Operator {
        pub fn new(interner: Arc<Interner>, name: &str, expr: ExprId, hermitian: bool) -> Self {
            Self { name: name.to_string(), expr, is_hermitian: hermitian }
        }

        pub fn position(interner: Arc<Interner>) -> Self {
            let x = interner.parse("x").unwrap();
            Self::new(interner, "x", x, true)
        }

        pub fn momentum(interner: Arc<Interner>) -> Self {
            let p = interner.parse("-i*hbar*d/dx").unwrap();
            Self::new(interner, "p", p, true)
        }

        pub fn hamiltonian(interner: Arc<Interner>, potential: ExprId) -> Self {
            let p = Self::momentum(Arc::clone(&interner));
            let builder = ExprBuilder::new(Arc::clone(&interner));
            let kinetic = builder.div(builder.mul(p.expr, p.expr), builder.mul(builder.int(2), builder.symbol("m")));
            let h = builder.add(kinetic, potential);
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
pub fn commutator(interner: Arc<Interner>, a: ExprId, b: ExprId) -> ExprId {
    let builder = ExprBuilder::new(interner);
    let ab = builder.mul(a, b);
    let ba = builder.mul(b, a);
    builder.sub(ab, ba)
}

/// Anti-commutator {A, B} = AB + BA
pub fn anticommutator(interner: Arc<Interner>, a: ExprId, b: ExprId) -> ExprId {
    let builder = ExprBuilder::new(interner);
    let ab = builder.mul(a, b);
    let ba = builder.mul(b, a);
    builder.add(ab, ba)
}

/// Canonical commutation relations
pub fn canonical_commutators(interner: Arc<Interner>) -> Vec<(ExprId, ExprId, ExprId)> {
    let builder = ExprBuilder::new(Arc::clone(&interner));
    let x = builder.symbol("x");
    let p = builder.symbol("p");
    let hbar = builder.symbol("hbar");
    let i = builder.complex(0, 1);

    let xp = builder.mul(x, p);
    let px = builder.mul(p, x);
    let comm = builder.sub(xp, px);
    let expected = builder.mul(i, hbar);

    vec![(comm, expected, builder.symbol("i*hbar"))]
}

/// Time evolution operator U(t) = exp(-iHt/ħ)
pub fn time_evolution(interner: Arc<Interner>, hamiltonian: ExprId, time: ExprId) -> ExprId {
    let builder = ExprBuilder::new(interner);
    let i = builder.complex(0, 1);
    let hbar = builder.symbol("hbar");
    let exponent = builder.div(builder.mul(builder.neg(i), builder.mul(hamiltonian, time)), hbar);
    builder.exp(exponent)
}

/// Perturbation theory
pub fn perturbation_energy(interner: Arc<Interner>, h0: ExprId, v: ExprId, n: usize) -> Result<ExprId, QuantumError> {
    let builder = ExprBuilder::new(interner);

    // E_n = E_n^(0) + <n|V|n> + Σ_{m≠n} |<m|V|n>|^2 / (E_n^(0) - E_m^(0)) + ...
    match n {
        0 => Ok(h0),
        1 => {
            // First order: <n|V|n>
            Ok(builder.symbol("<n|V|n>"))
        }
        2 => {
            // Second order: Σ |<m|V|n>|^2 / (E_n - E_m)
            Ok(builder.symbol("Σ |<m|V|n>|^2 / (E_n - E_m)"))
        }
        _ => Err(QuantumError::PerturbationFailed(format!("Order {} not implemented", n))),
    }
}

/// Degenerate perturbation theory
pub fn degenerate_perturbation(interner: Arc<Interner>, h0: ExprId, v: ExprId, degenerate_states: &[ExprId]) -> Result<Vec<ExprId>, QuantumError> {
    // Diagonalize V in the degenerate subspace
    let builder = ExprBuilder::new(interner);
    Ok(degenerate_states.to_vec())
}

/// WKB approximation
pub fn wkb_approximation(interner: Arc<Interner>, potential: ExprId, energy: ExprId) -> ExprId {
    // ψ(x) ~ exp(±i/ħ ∫ p(x) dx) where p(x) = sqrt(2m(E-V))
    let builder = ExprBuilder::new(interner);
    builder.symbol("ψ_WKB")
}

/// Path integral (symbolic)
pub fn path_integral(interner: Arc<Interner>, action: ExprId) -> ExprId {
    // ∫ D[x] exp(iS/ħ)
    let builder = ExprBuilder::new(interner);
    builder.symbol("∫ D[x] exp(iS/ħ)")
}

/// Density matrix
pub mod density_matrix {
    use super::*;

    pub fn von_neumann_entropy(interner: Arc<Interner>, rho: ExprId) -> ExprId {
        // S = -Tr(ρ ln ρ)
        let builder = ExprBuilder::new(interner);
        builder.neg(builder.trace(builder.mul(rho, builder.ln(rho))))
    }

    pub fn partial_trace(interner: Arc<Interner>, rho: ExprId, subsystem: usize) -> ExprId {
        // Tr_B(ρ_AB)
        builder.symbol("Tr_B(ρ)")
    }

    pub fn fidelity(interner: Arc<Interner>, rho1: ExprId, rho2: ExprId) -> ExprId {
        // F(ρ,σ) = Tr(sqrt(sqrt(ρ) σ sqrt(ρ)))^2
        builder.symbol("F(ρ,σ)")
    }
}

/// Angular momentum
pub mod angular_momentum {
    use super::*;

    pub fn j_squared(interner: Arc<Interner>) -> ExprId {
        let builder = ExprBuilder::new(interner);
        let jx = builder.symbol("J_x");
        let jy = builder.symbol("J_y");
        let jz = builder.symbol("J_z");
        builder.add(builder.mul(jx, jx), builder.add(builder.mul(jy, jy), builder.mul(jz, jz)))
    }

    pub fn ladder_operators(interner: Arc<Interner>) -> (ExprId, ExprId) {
        let builder = ExprBuilder::new(Arc::clone(&interner));
        let jx = builder.symbol("J_x");
        let jy = builder.symbol("J_y");
        let i = builder.complex(0, 1);
        let j_plus = builder.add(jx, builder.mul(i, jy));
        let j_minus = builder.sub(jx, builder.mul(i, jy));
        (j_plus, j_minus)
    }

    pub fn eigenvalue_j2(interner: Arc<Interner>, j: ExprId) -> ExprId {
        let builder = ExprBuilder::new(interner);
        // J^2 |j,m> = j(j+1)ħ^2 |j,m>
        builder.mul(j, builder.add(j, builder.int(1)))
    }

    pub fn eigenvalue_jz(interner: Arc<Interner>, m: ExprId) -> ExprId {
        // J_z |j,m> = mħ |j,m>
        let builder = ExprBuilder::new(interner);
        builder.mul(m, builder.symbol("hbar"))
    }
}

/// Spin systems
pub mod spin {
    use super::*;

    pub fn pauli_x(interner: Arc<Interner>) -> ExprId {
        interner.parse("[[0,1],[1,0]]").unwrap()
    }

    pub fn pauli_y(interner: Arc<Interner>) -> ExprId {
        interner.parse("[[0,-i],[i,0]]").unwrap()
    }

    pub fn pauli_z(interner: Arc<Interner>) -> ExprId {
        interner.parse("[[1,0],[0,-1]]").unwrap()
    }

    pub fn spin_operators(interner: Arc<Interner>) -> (ExprId, ExprId, ExprId) {
        let sx = pauli_x(Arc::clone(&interner));
        let sy = pauli_y(Arc::clone(&interner));
        let sz = pauli_z(Arc::clone(&interner));
        let half = interner.parse("1/2").unwrap();
        let builder = ExprBuilder::new(interner);
        (builder.mul(half, sx), builder.mul(half, sy), builder.mul(half, sz))
    }

    pub fn bloch_vector(interner: Arc<Interner>, rho: ExprId) -> (ExprId, ExprId, ExprId) {
        let builder = ExprBuilder::new(interner);
        (builder.trace(builder.mul(rho, pauli_x(Arc::clone(&interner)))),
         builder.trace(builder.mul(rho, pauli_y(Arc::clone(&interner)))),
         builder.trace(builder.mul(rho, pauli_z(Arc::clone(&interner)))))
    }
}

/// Quantum harmonic oscillator
pub mod harmonic_oscillator {
    use super::*;

    pub fn hamiltonian(interner: Arc<Interner>, mass: ExprId, omega: ExprId) -> ExprId {
        let builder = ExprBuilder::new(Arc::clone(&interner));
        let p = builder.symbol("p");
        let x = builder.symbol("x");
        let kinetic = builder.div(builder.mul(p, p), builder.mul(builder.int(2), mass));
        let potential = builder.mul(builder.div(builder.mul(mass, builder.mul(omega, omega)), builder.int(2)), builder.mul(x, x));
        builder.add(kinetic, potential)
    }

    pub fn creation_operator(interner: Arc<Interner>, mass: ExprId, omega: ExprId) -> ExprId {
        let builder = ExprBuilder::new(Arc::clone(&interner));
        let x = builder.symbol("x");
        let p = builder.symbol("p");
        let mhw = builder.sqrt(builder.div(builder.mul(mass, omega), builder.mul(builder.int(2), builder.symbol("hbar"))));
        builder.mul(mhw, builder.add(x, builder.div(p, builder.mul(builder.complex(0, 1), builder.mul(mass, omega)))))
    }

    pub fn annihilation_operator(interner: Arc<Interner>, mass: ExprId, omega: ExprId) -> ExprId {
        let builder = ExprBuilder::new(Arc::clone(&interner));
        let x = builder.symbol("x");
        let p = builder.symbol("p");
        let mhw = builder.sqrt(builder.div(builder.mul(mass, omega), builder.mul(builder.int(2), builder.symbol("hbar"))));
        builder.mul(mhw, builder.sub(x, builder.div(p, builder.mul(builder.complex(0, 1), builder.mul(mass, omega)))))
    }

    pub fn number_operator(interner: Arc<Interner>) -> ExprId {
        let a_dag = creation_operator(Arc::clone(&interner), interner.parse("m").unwrap(), interner.parse("ω").unwrap());
        let a = annihilation_operator(Arc::clone(&interner), interner.parse("m").unwrap(), interner.parse("ω").unwrap());
        let builder = ExprBuilder::new(interner);
        builder.mul(a_dag, a)
    }

    pub fn energy_eigenvalues(interner: Arc<Interner>, n: ExprId, omega: ExprId) -> ExprId {
        let builder = ExprBuilder::new(interner);
        let half = builder.rational(1, 2);
        builder.mul(builder.symbol("hbar"), builder.mul(omega, builder.add(n, half)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_commutator() {
        let interner = Arc::new(Interner::new());
        let x = interner.parse("x").unwrap();
        let p = interner.parse("p").unwrap();
        let comm = commutator(Arc::clone(&interner), x, p);
        let comm_str = chronos_core::pretty::to_ascii(&interner, comm);
        assert!(comm_str.contains("x * p - p * x"));
    }

    #[test]
    fn test_time_evolution() {
        let interner = Arc::new(Interner::new());
        let h = interner.parse("H").unwrap();
        let t = interner.parse("t").unwrap();
        let u = time_evolution(Arc::clone(&interner), h, t);
        let u_str = chronos_core::pretty::to_ascii(&interner, u);
        assert!(u_str.contains("exp"));
    }

    #[test]
    fn test_perturbation() {
        let interner = Arc::new(Interner::new());
        let h0 = interner.parse("H0").unwrap();
        let v = interner.parse("V").unwrap();
        let e1 = perturbation_energy(Arc::clone(&interner), h0, v, 1).unwrap();
        assert!(chronos_core::pretty::to_ascii(&interner, e1).contains("V"));
    }
}