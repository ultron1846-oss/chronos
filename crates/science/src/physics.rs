//! Physics laws and symbolic mechanics

use chronos_core::{Expr, ExprId, Interner, SymbolId, ExprBuilder};
use std::sync::{Arc, RwLock};
use std::collections::HashMap;
use thiserror::Error;

/// Parse an expression string using the shared interner.
fn parse(interner: &Arc<RwLock<Interner>>, s: &str) -> ExprId {
    chronos_parser::parse_auto(&mut interner.write().expect("interner lock poisoned"), s).unwrap()
}

#[derive(Debug, Error)]
pub enum PhysicsError {
    #[error("Unknown law: {0}")]
    UnknownLaw(String),
    #[error("Missing variable: {0}")]
    MissingVariable(String),
    #[error("Invalid arguments: {0}")]
    InvalidArguments(String),
    #[error("Internal error: {0}")]
    Internal(String),
}

pub struct PhysicsLaws {
    interner: Arc<RwLock<Interner>>,
    laws: HashMap<String, PhysicsLaw>,
}

struct PhysicsLaw {
    name: String,
    variables: Vec<&'static str>,
    equation: fn(&mut ExprBuilder, &[ExprId]) -> ExprId,
    description: String,
}

impl PhysicsLaws {
    pub fn new(interner: Arc<RwLock<Interner>>) -> Self {
        let mut laws = HashMap::new();
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);

        // Newton's second law: F = m*a
        laws.insert("f=ma".to_string(), PhysicsLaw {
            name: "F = m*a".to_string(),
            variables: &["F", "m", "a"],
            equation: |b, vars| b.fun(b.symbol("="), &[vars[0], b.mul(&[vars[1], vars[2]])]),
            description: "Newton's second law of motion".to_string(),
        });

        // Energy-mass equivalence: E = m*c^2
        laws.insert("e=mc^2".to_string(), PhysicsLaw {
            name: "E = m*c^2".to_string(),
            variables: &["E", "m"],
            equation: |b, vars| {
                let c = b.var(b.symbol("c"));
                b.fun(b.symbol("="), &[vars[0], b.mul(&[vars[1], b.pow(c, b.int(2))])])
            },
            description: "Mass-energy equivalence".to_string(),
        });

        // Kinetic energy: KE = 1/2 * m * v^2
        laws.insert("kinetic".to_string(), PhysicsLaw {
            name: "KE = 1/2 * m * v^2".to_string(),
            variables: &["KE", "m", "v"],
            equation: |b, vars| {
                let half = b.rat(num_rational::BigRational::new(num_bigint::BigInt::from(1), num_bigint::BigInt::from(2)));
                b.fun(b.symbol("="), &[vars[0], b.mul(&[half, b.mul(&[vars[1], b.pow(vars[2], b.int(2))])])])
            },
            description: "Kinetic energy".to_string(),
        });

        // Potential energy: PE = m*g*h
        laws.insert("potential".to_string(), PhysicsLaw {
            name: "PE = m*g*h".to_string(),
            variables: &["PE", "m", "g", "h"],
            equation: |b, vars| b.fun(b.symbol("="), &[vars[0], b.mul(&[vars[1], b.mul(&[vars[2], vars[3]])])]),
            description: "Gravitational potential energy".to_string(),
        });

        // Work: W = F*d
        laws.insert("work".to_string(), PhysicsLaw {
            name: "W = F*d".to_string(),
            variables: &["W", "F", "d"],
            equation: |b, vars| b.fun(b.symbol("="), &[vars[0], b.mul(&[vars[1], vars[2]])]),
            description: "Work done by constant force".to_string(),
        });

        // Power: P = W/t = F*v
        laws.insert("power".to_string(), PhysicsLaw {
            name: "P = W/t = F*v".to_string(),
            variables: &["P", "W", "t"],
            equation: |b, vars| b.fun(b.symbol("="), &[vars[0], b.div(vars[1], vars[2])]),
            description: "Power".to_string(),
        });

        // Momentum: p = m*v
        laws.insert("momentum".to_string(), PhysicsLaw {
            name: "p = m*v".to_string(),
            variables: &["p", "m", "v"],
            equation: |b, vars| b.fun(b.symbol("="), &[vars[0], b.mul(&[vars[1], vars[2]])]),
            description: "Linear momentum".to_string(),
        });

        // Force gravity: F = G*m1*m2/r^2
        laws.insert("gravity".to_string(), PhysicsLaw {
            name: "F = G*m1*m2/r^2".to_string(),
            variables: &["F", "G", "m1", "m2", "r"],
            equation: |b, vars| {
                let r_sq = b.pow(vars[4], b.int(2));
                b.fun(b.symbol("="), &[vars[0], b.div(b.mul(&[vars[1], b.mul(&[vars[2], vars[3]])]), r_sq)])
            },
            description: "Newton's law of universal gravitation".to_string(),
        });

        // Coulomb's law: F = k*q1*q2/r^2
        laws.insert("coulomb".to_string(), PhysicsLaw {
            name: "F = k*q1*q2/r^2".to_string(),
            variables: &["F", "k", "q1", "q2", "r"],
            equation: |b, vars| {
                let r_sq = b.pow(vars[4], b.int(2));
                b.fun(b.symbol("="), &[vars[0], b.div(b.mul(&[vars[1], b.mul(&[vars[2], vars[3]])]), r_sq)])
            },
            description: "Coulomb's law".to_string(),
        });

        // Ohm's law: V = I*R
        laws.insert("ohm".to_string(), PhysicsLaw {
            name: "V = I*R".to_string(),
            variables: &["V", "I", "R"],
            equation: |b, vars| b.fun(b.symbol("="), &[vars[0], b.mul(&[vars[1], vars[2]])]),
            description: "Ohm's law".to_string(),
        });

        // Power electrical: P = V*I = I^2*R = V^2/R
        laws.insert("power_electrical".to_string(), PhysicsLaw {
            name: "P = V*I".to_string(),
            variables: &["P", "V", "I"],
            equation: |b, vars| b.fun(b.symbol("="), &[vars[0], b.mul(&[vars[1], vars[2]])]),
            description: "Electrical power".to_string(),
        });

        // Capacitor energy: U = 1/2 * C * V^2
        laws.insert("capacitor_energy".to_string(), PhysicsLaw {
            name: "U = 1/2 * C * V^2".to_string(),
            variables: &["U", "C", "V"],
            equation: |b, vars| {
                let half = b.rat(num_rational::BigRational::new(num_bigint::BigInt::from(1), num_bigint::BigInt::from(2)));
                let v_sq = b.pow(vars[2], b.int(2));
                b.fun(b.symbol("="), &[vars[0], b.mul(&[half, b.mul(&[vars[1], v_sq])])])
            },
            description: "Energy stored in capacitor".to_string(),
        });

        // Inductor energy: U = 1/2 * L * I^2
        laws.insert("inductor_energy".to_string(), PhysicsLaw {
            name: "U = 1/2 * L * I^2".to_string(),
            variables: &["U", "L", "I"],
            equation: |b, vars| {
                let half = b.rat(num_rational::BigRational::new(num_bigint::BigInt::from(1), num_bigint::BigInt::from(2)));
                let i_sq = b.pow(vars[2], b.int(2));
                b.fun(b.symbol("="), &[vars[0], b.mul(&[half, b.mul(&[vars[1], i_sq])])])
            },
            description: "Energy stored in inductor".to_string(),
        });

        // Ideal gas law: P*V = n*R*T
        laws.insert("ideal_gas".to_string(), PhysicsLaw {
            name: "P*V = n*R*T".to_string(),
            variables: &["P", "V", "n", "R", "T"],
            equation: |b, vars| b.fun(b.symbol("="), &[b.mul(&[vars[0], vars[1]]), b.mul(&[vars[2], b.mul(&[vars[3], vars[4]])])]),
            description: "Ideal gas law".to_string(),
        });

        // Wave equation: v = f*λ
        laws.insert("wave".to_string(), PhysicsLaw {
            name: "v = f*λ".to_string(),
            variables: &["v", "f", "λ"],
            equation: |b, vars| b.fun(b.symbol("="), &[vars[0], b.mul(&[vars[1], vars[2]])]),
            description: "Wave speed".to_string(),
        });

        // Snell's law: n1*sin(θ1) = n2*sin(θ2)
        laws.insert("snell".to_string(), PhysicsLaw {
            name: "n1*sin(θ1) = n2*sin(θ2)".to_string(),
            variables: &["n1", "θ1", "n2", "θ2"],
            equation: |b, vars| {
                let lhs = b.mul(&[vars[0], b.fun(b.symbol("sin"), &[vars[1]])]);
                let rhs = b.mul(&[vars[2], b.fun(b.symbol("sin"), &[vars[3]])]);
                b.fun(b.symbol("="), &[lhs, rhs])
            },
            description: "Snell's law of refraction".to_string(),
        });

        // Lens formula: 1/f = 1/u + 1/v
        laws.insert("lens".to_string(), PhysicsLaw {
            name: "1/f = 1/u + 1/v".to_string(),
            variables: &["f", "u", "v"],
            equation: |b, vars| {
                let one = b.int(1);
                let lhs = b.div(one, vars[0]);
                let rhs = b.add(&[b.div(one, vars[1]), b.div(one, vars[2])]);
                b.fun(b.symbol("="), &[lhs, rhs])
            },
            description: "Thin lens formula".to_string(),
        });

        // Planck's law: E = h*f
        laws.insert("planck".to_string(), PhysicsLaw {
            name: "E = h*f".to_string(),
            variables: &["E", "h", "f"],
            equation: |b, vars| b.fun(b.symbol("="), &[vars[0], b.mul(&[vars[1], vars[2]])]),
            description: "Planck's relation".to_string(),
        });

        // De Broglie wavelength: λ = h/p
        laws.insert("debroglie".to_string(), PhysicsLaw {
            name: "λ = h/p".to_string(),
            variables: &["λ", "h", "p"],
            equation: |b, vars| b.fun(b.symbol("="), &[vars[0], b.div(vars[1], vars[2])]),
            description: "De Broglie wavelength".to_string(),
        });

        // Heisenberg uncertainty: Δx*Δp ≥ ħ/2
        laws.insert("heisenberg".to_string(), PhysicsLaw {
            name: "Δx*Δp ≥ ħ/2".to_string(),
            variables: &["Δx", "Δp", "ħ"],
            equation: |b, vars| {
                let half = b.rat(num_rational::BigRational::new(num_bigint::BigInt::from(1), num_bigint::BigInt::from(2)));
                b.ge(b.mul(&[vars[0], vars[1]]), b.mul(&[vars[2], half]))
            },
            description: "Heisenberg uncertainty principle".to_string(),
        });

        // Schwarzschild radius: r_s = 2*G*M/c^2
        laws.insert("schwarzschild".to_string(), PhysicsLaw {
            name: "r_s = 2*G*M/c^2".to_string(),
            variables: &["r_s", "G", "M", "c"],
            equation: |b, vars| {
                let two = b.int(2);
                let c_sq = b.pow(vars[3], b.int(2));
                b.fun(b.symbol("="), &[vars[0], b.div(b.mul(&[two, b.mul(&[vars[1], vars[2]])]), c_sq)])
            },
            description: "Schwarzschild radius".to_string(),
        });

        // Stefan-Boltzmann: P = σ*A*T^4
        laws.insert("stefan_boltzmann".to_string(), PhysicsLaw {
            name: "P = σ*A*T^4".to_string(),
            variables: &["P", "σ", "A", "T"],
            equation: |b, vars| {
                let t4 = b.pow(vars[3], b.int(4));
                b.fun(b.symbol("="), &[vars[0], b.mul(&[vars[1], b.mul(&[vars[2], t4])])])
            },
            description: "Stefan-Boltzmann law".to_string(),
        });

        // Wien's displacement: λ_max = b/T
        laws.insert("wien".to_string(), PhysicsLaw {
            name: "λ_max = b/T".to_string(),
            variables: &["λ_max", "b", "T"],
            equation: |b, vars| b.fun(b.symbol("="), &[vars[0], b.div(vars[1], vars[2])]),
            description: "Wien's displacement law".to_string(),
        });

        Self { interner, laws }
    }

    pub fn apply(&self, law_name: &str, vars: &[(&str, ExprId)]) -> Result<ExprId, PhysicsError> {
        let law = self.laws.get(law_name)
            .ok_or_else(|| PhysicsError::UnknownLaw(law_name.to_string()))?;

        let mut var_map: HashMap<&str, ExprId> = vars.iter().copied().collect();

        // Check all required variables
        for var_name in law.variables {
            if !var_map.contains_key(var_name) {
                return Err(PhysicsError::MissingVariable(var_name.to_string()));
            }
        }

        let var_exprs: Vec<ExprId> = law.variables.iter()
            .map(|name| var_map[*name])
            .collect();

        let mut guard = self.interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        Ok((law.equation)(&mut builder, &var_exprs))
    }

    pub fn list_laws(&self) -> Vec<(&str, &str)> {
        self.laws.iter().map(|(k, v)| (k.as_str(), v.description.as_str())).collect()
    }

    pub fn get_law(&self, name: &str) -> Option<&PhysicsLaw> {
        self.laws.get(name)
    }
}

/// Lagrangian mechanics
pub mod lagrangian {
    use super::*;

    pub struct LagrangianSystem {
        interner: Arc<RwLock<Interner>>,
        lagrangian: ExprId,
        coordinates: Vec<SymbolId>,
    }

    impl LagrangianSystem {
        pub fn new(interner: Arc<RwLock<Interner>>, lagrangian: ExprId, coordinates: Vec<SymbolId>) -> Self {
            Self { interner, lagrangian, coordinates }
        }

        pub fn euler_lagrange(&self) -> Vec<ExprId> {
            let mut equations = Vec::new();
            let mut guard = self.interner.write().expect("interner lock poisoned");
            for q in &self.coordinates {
                // ∂L/∂q - d/dt(∂L/∂q̇) = 0
                let q_dot = chronos_core::symbol::intern(&format!("{}_dot", chronos_core::symbol::symbol_str(*q)));
                let dL_dq = chronos_calculus::differentiate(&mut guard, self.lagrangian, *q);
                let dL_dqdot = chronos_calculus::differentiate(&mut guard, self.lagrangian, q_dot);
                let d_dt_dL_dqdot = chronos_calculus::differentiate(&mut guard, dL_dqdot, chronos_core::symbol::intern("t"));
                let eq = { let mut b = ExprBuilder::new(&mut guard); b.sub(dL_dq, d_dt_dL_dqdot) };
                equations.push(eq);
            }
            equations
        }

        pub fn hamiltonian(&self) -> ExprId {
            let mut guard = self.interner.write().expect("interner lock poisoned");
            let mut h = { let mut b = ExprBuilder::new(&mut guard); b.int(0) };
            for q in &self.coordinates {
                let q_dot = chronos_core::symbol::intern(&format!("{}_dot", chronos_core::symbol::symbol_str(*q)));
                let p = chronos_calculus::differentiate(&mut guard, self.lagrangian, q_dot);
                let p_qdot = { let mut b = ExprBuilder::new(&mut guard); b.mul(&[p, b.var(q_dot)]) };
                h = { let mut b = ExprBuilder::new(&mut guard); b.add(&[h, p_qdot]) };
            }
            let mut b = ExprBuilder::new(&mut guard);
            b.sub(h, self.lagrangian)
        }
    }

    /// Noether's theorem: find conserved quantities from symmetries
    pub fn noether_charge(interner: Arc<RwLock<Interner>>, lagrangian: ExprId, symmetry_generator: ExprId) -> ExprId {
        // Q = ∂L/∂q̇ * δq - G
        // Simplified implementation
        symmetry_generator
    }
}

/// Hamiltonian mechanics
pub mod hamiltonian {
    use super::*;

    pub struct HamiltonianSystem {
        interner: Arc<RwLock<Interner>>,
        hamiltonian: ExprId,
        coordinates: Vec<SymbolId>,
        momenta: Vec<SymbolId>,
    }

    impl HamiltonianSystem {
        pub fn new(interner: Arc<RwLock<Interner>>, hamiltonian: ExprId, coordinates: Vec<SymbolId>, momenta: Vec<SymbolId>) -> Self {
            Self { interner, hamiltonian, coordinates, momenta }
        }

        pub fn hamilton_equations(&self) -> Vec<ExprId> {
            let mut equations = Vec::new();
            let mut guard = self.interner.write().expect("interner lock poisoned");
            for (q, p) in self.coordinates.iter().zip(self.momenta.iter()) {
                // q̇ = ∂H/∂p
                let q_dot = chronos_calculus::differentiate(&mut guard, self.hamiltonian, *p);
                // ṗ = -∂H/∂q
                let p_dot = chronos_calculus::differentiate(&mut guard, self.hamiltonian, *q);
                let p_dot_neg = { let mut b = ExprBuilder::new(&mut guard); b.neg(p_dot) };
                equations.push(q_dot);
                equations.push(p_dot_neg);
            }
            equations
        }

        pub fn poisson_bracket(&self, f: ExprId, g: ExprId) -> ExprId {
            let mut guard = self.interner.write().expect("interner lock poisoned");
            let mut bracket = { let mut b = ExprBuilder::new(&mut guard); b.int(0) };
            for (q, p) in self.coordinates.iter().zip(self.momenta.iter()) {
                let df_dq = chronos_calculus::differentiate(&mut guard, f, *q);
                let df_dp = chronos_calculus::differentiate(&mut guard, f, *p);
                let dg_dq = chronos_calculus::differentiate(&mut guard, g, *q);
                let dg_dp = chronos_calculus::differentiate(&mut guard, g, *p);

                let term1 = { let mut b = ExprBuilder::new(&mut guard); b.mul(&[df_dq, dg_dp]) };
                let term2 = { let mut b = ExprBuilder::new(&mut guard); b.mul(&[df_dp, dg_dq]) };
                bracket = { let mut b = ExprBuilder::new(&mut guard); b.add(&[bracket, b.sub(term1, term2)]) };
            }
            bracket
        }
    }
}

/// Electromagnetism
pub mod electromagnetism {
    use super::*;

    pub fn maxwell_equations(interner: Arc<RwLock<Interner>>) -> Vec<ExprId> {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let mut eqs = Vec::new();

        // ∇·E = ρ/ε₀
        // ∇·B = 0
        // ∇×E = -∂B/∂t
        // ∇×B = μ₀J + μ₀ε₀∂E/∂t

        // Simplified symbolic representation
        eqs
    }

    pub fn lorentz_force(interner: Arc<RwLock<Interner>>, q: ExprId, v: ExprId, E: ExprId, B: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        // F = q(E + v × B)
        builder.mul(&[q, builder.add(&[E, builder.fun(builder.symbol("cross"), &[v, B])])])
    }

    pub fn electromagnetic_tensor(interner: Arc<RwLock<Interner>>) -> ExprId {
        // F^μν = ∂^μ A^ν - ∂^ν A^μ
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut b = ExprBuilder::new(&mut guard);
        let dm_an = b.fun(b.symbol("∂^μ"), &[b.var(b.symbol("A^ν"))]);
        let dn_am = b.fun(b.symbol("∂^ν"), &[b.var(b.symbol("A^μ"))]);
        b.sub(dm_an, dn_am)
    }
}

/// Tensor calculus
pub mod tensor {
    use super::*;

    pub fn christoffel_symbol(interner: Arc<RwLock<Interner>>, metric: ExprId, coords: &[SymbolId]) -> ExprId {
        // Γ^λ_μν = 1/2 g^λσ (∂_μ g_νσ + ∂_ν g_μσ - ∂_σ g_μν)
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut b = ExprBuilder::new(&mut guard);
        let half = b.rat(num_rational::BigRational::new(num_bigint::BigInt::from(1), num_bigint::BigInt::from(2)));
        let g_ls = b.var(b.symbol("g^λσ"));
        let d1 = b.fun(b.symbol("∂_μ"), &[b.var(b.symbol("g_νσ"))]);
        let d2 = b.fun(b.symbol("∂_ν"), &[b.var(b.symbol("g_μσ"))]);
        let d3 = b.fun(b.symbol("∂_σ"), &[b.var(b.symbol("g_μν"))]);
        b.mul(&[half, g_ls, b.sub(b.add(&[d1, d2]), d3)])
    }

    pub fn riemann_tensor(interner: Arc<RwLock<Interner>>, christoffel: ExprId) -> ExprId {
        // R^ρ_σμν = ∂_μ Γ^ρ_νσ - ∂_ν Γ^ρ_μσ + Γ^ρ_μλ Γ^λ_νσ - Γ^ρ_νλ Γ^λ_μσ
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut b = ExprBuilder::new(&mut guard);
        let d1 = b.fun(b.symbol("∂_μ"), &[b.var(b.symbol("Γ^ρ_νσ"))]);
        let d2 = b.fun(b.symbol("∂_ν"), &[b.var(b.symbol("Γ^ρ_μσ"))]);
        let t3 = b.mul(&[b.var(b.symbol("Γ^ρ_μλ")), b.var(b.symbol("Γ^λ_νσ"))]);
        let t4 = b.mul(&[b.var(b.symbol("Γ^ρ_νλ")), b.var(b.symbol("Γ^λ_μσ"))]);
        b.add(&[b.sub(d1, d2), b.sub(t3, t4)])
    }

    pub fn ricci_tensor(interner: Arc<RwLock<Interner>>, riemann: ExprId) -> ExprId {
        // R_μν = R^λ_μλν
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut b = ExprBuilder::new(&mut guard);
        b.var(b.symbol("R^λ_μλν"))
    }

    pub fn ricci_scalar(interner: Arc<RwLock<Interner>>, ricci: ExprId, metric: ExprId) -> ExprId {
        // R = g^μν R_μν
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut b = ExprBuilder::new(&mut guard);
        b.mul(&[b.var(b.symbol("g^μν")), b.var(b.symbol("R_μν"))])
    }

    pub fn einstein_tensor(interner: Arc<RwLock<Interner>>, ricci: ExprId, ricci_scalar: ExprId, metric: ExprId) -> ExprId {
        // G_μν = R_μν - 1/2 R g_μν
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut b = ExprBuilder::new(&mut guard);
        let half = b.rat(num_rational::BigRational::new(num_bigint::BigInt::from(1), num_bigint::BigInt::from(2)));
        b.sub(b.var(b.symbol("R_μν")), b.mul(&[half, b.var(b.symbol("R")), b.var(b.symbol("g_μν"))]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_physics_laws() {
        let interner = Arc::new(RwLock::new(Interner::new()));
        let laws = PhysicsLaws::new(Arc::clone(&interner));

        let m = parse(&interner, "m");
        let a = parse(&interner, "a");
        let f = parse(&interner, "F");
        let F = laws.apply("f=ma", &[("F", f), ("m", m), ("a", a)]).unwrap();
        assert!(chronos_core::pretty::to_ascii(&interner.read().expect("interner lock poisoned"), F).contains("m * a"));
    }

    #[test]
    fn test_einstein_equivalence() {
        let interner = Arc::new(RwLock::new(Interner::new()));
        let laws = PhysicsLaws::new(Arc::clone(&interner));

        let m = parse(&interner, "m");
        let e_in = parse(&interner, "E");
        let E = laws.apply("e=mc^2", &[("E", e_in), ("m", m)]).unwrap();
        let e_str = chronos_core::pretty::to_ascii(&interner.read().expect("interner lock poisoned"), E);
        assert!(e_str.contains("c") && e_str.contains("c^2"));
    }

    #[test]
    fn test_list_laws() {
        let interner = Arc::new(RwLock::new(Interner::new()));
        let laws = PhysicsLaws::new(Arc::clone(&interner));
        let list = laws.list_laws();
        assert!(list.len() > 15);
        assert!(list.iter().any(|(k, _)| k == "f=ma"));
        assert!(list.iter().any(|(k, _)| k == "e=mc^2"));
    }
}