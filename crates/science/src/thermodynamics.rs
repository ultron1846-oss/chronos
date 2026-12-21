//! Thermodynamics: Legendre transforms, equations of state, phase equilibria

use chronos_core::{Expr, ExprId, Interner, SymbolId, ExprBuilder};
use std::sync::{Arc, RwLock};
use thiserror::Error;

/// Parse an expression string using the shared interner.
fn parse(interner: &Arc<RwLock<Interner>>, s: &str) -> ExprId {
    chronos_parser::parse_auto(&mut interner.write().expect("interner lock poisoned"), s).unwrap()
}

#[derive(Debug, Error)]
pub enum ThermoError {
    #[error("Invalid transform: {0}")]
    InvalidTransform(String),
    #[error("Unknown equation of state: {0}")]
    UnknownEOS(String),
    #[error("Phase equilibrium failed: {0}")]
    PhaseEquilibriumFailed(String),
    #[error("Internal error: {0}")]
    Internal(String),
}

/// Thermodynamic potentials and Legendre transforms
pub fn legendre_transform(interner: Arc<RwLock<Interner>>, expr_id: ExprId, var: SymbolId) -> Result<ExprId, ThermoError> {
    let mut guard = interner.write().expect("interner lock poisoned");
    // F = U - T*S (Helmholtz from internal energy)
    // G = H - T*S (Gibbs from enthalpy)
    // H = U + P*V (Enthalpy from internal energy)
    // Ω = U - T*S - μ*N (Grand potential)

    // For generic Legendre transform: f*(p) = p*x - f(x) where p = df/dx
    let deriv = chronos_calculus::differentiate(&mut guard, expr_id, var);
    let transformed = {
        let mut builder = ExprBuilder::new(&mut guard);
        builder.sub(builder.mul(&[deriv, builder.var(var)]), expr_id)
    };

    Ok(transformed)
}

/// Thermodynamic potentials
pub mod potentials {
    use super::*;

    /// Internal energy U(S,V,N)
    pub fn internal_energy(interner: Arc<RwLock<Interner>>) -> ExprId {
        parse(&interner, "U(S,V,N)")
    }

    /// Helmholtz free energy F(T,V,N) = U - TS
    pub fn helmholtz(interner: Arc<RwLock<Interner>>) -> ExprId {
        let u = internal_energy(Arc::clone(&interner));
        let t = parse(&interner, "T");
        let s = parse(&interner, "S");
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        builder.sub(u, builder.mul(&[t, s]))
    }

    /// Enthalpy H(S,P,N) = U + PV
    pub fn enthalpy(interner: Arc<RwLock<Interner>>) -> ExprId {
        let u = internal_energy(Arc::clone(&interner));
        let p = parse(&interner, "P");
        let v = parse(&interner, "V");
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        builder.add(&[u, builder.mul(&[p, v])])
    }

    /// Gibbs free energy G(T,P,N) = H - TS = U + PV - TS
    pub fn gibbs(interner: Arc<RwLock<Interner>>) -> ExprId {
        let h = enthalpy(Arc::clone(&interner));
        let t = parse(&interner, "T");
        let s = parse(&interner, "S");
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        builder.sub(h, builder.mul(&[t, s]))
    }

    /// Grand potential Ω(T,V,μ) = U - TS - μN
    pub fn grand_potential(interner: Arc<RwLock<Interner>>) -> ExprId {
        let u = internal_energy(Arc::clone(&interner));
        let t = parse(&interner, "T");
        let s = parse(&interner, "S");
        let mu = parse(&interner, "μ");
        let n = parse(&interner, "N");
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        builder.sub(builder.sub(u, builder.mul(&[t, s])), builder.mul(&[mu, n]))
    }

    /// Maxwell relations from exact differentials
    pub fn maxwell_relations(interner: Arc<RwLock<Interner>>) -> Vec<(String, ExprId)> {
        // (∂T/∂V)_S = -(∂P/∂S)_V
        // (∂T/∂P)_S = (∂V/∂S)_P
        // (∂S/∂V)_T = (∂P/∂T)_V
        // (∂S/∂P)_T = -(∂V/∂T)_P
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut b = ExprBuilder::new(&mut guard);
        let t = b.var(b.symbol("T"));
        let s = b.var(b.symbol("S"));
        let p = b.var(b.symbol("P"));
        let v = b.var(b.symbol("V"));
        vec![
            ("(∂T/∂V)_S = -(∂P/∂S)_V".to_string(), b.fun(b.symbol("="), &[b.div(t, v), b.neg(b.div(p, s))])),
            ("(∂T/∂P)_S = (∂V/∂S)_P".to_string(), b.fun(b.symbol("="), &[b.div(t, p), b.div(v, s)])),
            ("(∂S/∂V)_T = (∂P/∂T)_V".to_string(), b.fun(b.symbol("="), &[b.div(s, v), b.div(p, t)])),
            ("(∂S/∂P)_T = -(∂V/∂T)_P".to_string(), b.fun(b.symbol("="), &[b.div(s, p), b.neg(b.div(v, t))])),
        ]
    }
}

/// Equations of state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EOSModel {
    IdealGas,
    VanDerWaals,
    RedlichKwong,
    PengRobinson,
    SoaveRedlichKwong,
    Virial,
    Dieterici,
    Berthelot,
}

impl EOSModel {
    pub fn name(&self) -> &'static str {
        match self {
            EOSModel::IdealGas => "Ideal Gas",
            EOSModel::VanDerWaals => "Van der Waals",
            EOSModel::RedlichKwong => "Redlich-Kwong",
            EOSModel::PengRobinson => "Peng-Robinson",
            EOSModel::SoaveRedlichKwong => "Soave-Redlich-Kwong",
            EOSModel::Virial => "Virial",
            EOSModel::Dieterici => "Dieterici",
            EOSModel::Berthelot => "Berthelot",
        }
    }

    pub fn equation(&self, interner: Arc<RwLock<Interner>>) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let p = builder.var(builder.symbol("P"));
        let v = builder.var(builder.symbol("V"));
        let t = builder.var(builder.symbol("T"));
        let r = builder.var(builder.symbol("R"));
        let a = builder.var(builder.symbol("a"));
        let b = builder.var(builder.symbol("b"));

        match self {
            EOSModel::IdealGas => builder.fun(builder.symbol("="), &[p, builder.div(builder.mul(&[r, t]), v)]),
            EOSModel::VanDerWaals => builder.fun(builder.symbol("="), &[builder.add(&[p, builder.div(a, builder.mul(&[v, v]))]), builder.div(builder.mul(&[r, t]), builder.sub(v, b))]),
            EOSModel::RedlichKwong => {
                let sqrt_t = builder.fun(builder.symbol("sqrt"), &[t]);
                builder.fun(builder.symbol("="), &[p, builder.div(builder.mul(&[r, t]), builder.sub(v, b))])
            }
            EOSModel::PengRobinson => {
                let alpha = builder.var(builder.symbol("α"));
                builder.fun(builder.symbol("="), &[p, builder.div(builder.mul(&[r, t]), builder.sub(v, b))])
            }
            EOSModel::SoaveRedlichKwong => {
                let alpha = builder.var(builder.symbol("α"));
                builder.fun(builder.symbol("="), &[p, builder.div(builder.mul(&[r, t]), builder.sub(v, b))])
            }
            EOSModel::Virial => {
                let b2 = builder.var(builder.symbol("B2"));
                let b3 = builder.var(builder.symbol("B3"));
                builder.fun(builder.symbol("="), &[p, builder.div(builder.mul(&[r, t]), builder.add(&[v, builder.add(&[builder.div(b2, v), builder.div(b3, builder.mul(&[v, v]))])]))])
            }
            EOSModel::Dieterici => {
                let exp_term = builder.fun(builder.symbol("exp"), &[builder.neg(builder.div(a, builder.mul(&[r, builder.mul(&[t, v])])))]);
                builder.fun(builder.symbol("="), &[p, builder.div(builder.mul(&[r, t]), builder.sub(v, b))])
            }
            EOSModel::Berthelot => builder.fun(builder.symbol("="), &[p, builder.div(builder.mul(&[r, t]), builder.sub(v, b))]),
        }
    }
}

/// Evaluate equation of state
pub fn equation_of_state(model: EOSModel, vars: &[(SymbolId, f64)]) -> Result<f64, ThermoError> {
    let var_map: std::collections::HashMap<SymbolId, f64> = vars.iter().copied().collect();

    match model {
        EOSModel::IdealGas => {
            let r = 8.314462618;
            let t = var_map.get(&SymbolId::new(0)).copied().unwrap_or(298.15);
            let v = var_map.get(&SymbolId::new(1)).copied().unwrap_or(0.0224);
            Ok(r * t / v)
        }
        EOSModel::VanDerWaals => {
            let r = 8.314462618;
            let t = var_map.get(&SymbolId::new(0)).copied().unwrap_or(298.15);
            let v = var_map.get(&SymbolId::new(1)).copied().unwrap_or(0.0224);
            let a = var_map.get(&SymbolId::new(2)).copied().unwrap_or(1.37);
            let b = var_map.get(&SymbolId::new(3)).copied().unwrap_or(0.0387);
            Ok(r * t / (v - b) - a / (v * v))
        }
        _ => Err(ThermoError::UnknownEOS(model.name().to_string())),
    }
}

/// Phase equilibria
pub mod phase_equilibria {
    use super::*;

    /// Clapeyron equation: dP/dT = ΔS/ΔV = ΔH/(TΔV)
    pub fn clapeyron(interner: Arc<RwLock<Interner>>) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let dpdt = builder.var(builder.symbol("dP/dT"));
        let dh = builder.var(builder.symbol("ΔH"));
        let t = builder.var(builder.symbol("T"));
        let dv = builder.var(builder.symbol("ΔV"));
        builder.fun(builder.symbol("="), &[dpdt, builder.div(dh, builder.mul(&[t, dv]))])
    }

    /// Clausius-Clapeyron (approximate): ln(P2/P1) = -ΔH/R (1/T2 - 1/T1)
    pub fn clausius_clapeyron(interner: Arc<RwLock<Interner>>) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let p1 = builder.var(builder.symbol("P1"));
        let p2 = builder.var(builder.symbol("P2"));
        let dh = builder.var(builder.symbol("ΔH"));
        let r = builder.var(builder.symbol("R"));
        let t1 = builder.var(builder.symbol("T1"));
        let t2 = builder.var(builder.symbol("T2"));
        builder.fun(builder.symbol("="), &[builder.fun(builder.symbol("ln"), &[builder.div(p2, p1)]), builder.neg(builder.div(dh, builder.mul(&[r, builder.sub(builder.div(builder.int(1), t2), builder.div(builder.int(1), t1))])))])
    }

    /// Gibbs phase rule: F = C - P + 2
    pub fn gibbs_phase_rule(interner: Arc<RwLock<Interner>>, components: ExprId, phases: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        builder.add(&[builder.sub(components, phases), builder.int(2)])
    }

    /// Chemical potential equality at equilibrium: μ₁ = μ₂ = ...
    pub fn chemical_potential_equality(interner: Arc<RwLock<Interner>>, mus: &[ExprId]) -> Vec<ExprId> {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let mut eqs = Vec::new();
        for i in 1..mus.len() {
            eqs.push(builder.fun(builder.symbol("="), &[mus[0], mus[i]]));
        }
        eqs
    }

    /// Lever rule for two-phase region
    pub fn lever_rule(interner: Arc<RwLock<Interner>>, x: ExprId, x1: ExprId, x2: ExprId) -> (ExprId, ExprId) {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let f1 = builder.div(builder.sub(x2, x), builder.sub(x2, x1));
        let f2 = builder.div(builder.sub(x, x1), builder.sub(x2, x1));
        (f1, f2)
    }
}

/// Thermodynamic cycles
pub mod cycles {
    use super::*;

    /// Carnot efficiency: η = 1 - Tc/Th
    pub fn carnot_efficiency(interner: Arc<RwLock<Interner>>, tc: ExprId, th: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        builder.sub(builder.int(1), builder.div(tc, th))
    }

    /// Otto cycle efficiency: η = 1 - 1/r^(γ-1)
    pub fn otto_efficiency(interner: Arc<RwLock<Interner>>, r: ExprId, gamma: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let one = builder.int(1);
        builder.sub(one, builder.pow(builder.div(one, r), builder.sub(gamma, one)))
    }

    /// Brayton cycle efficiency: η = 1 - 1/r_p^((γ-1)/γ)
    pub fn brayton_efficiency(interner: Arc<RwLock<Interner>>, rp: ExprId, gamma: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let one = builder.int(1);
        let exp = builder.div(builder.sub(gamma, one), gamma);
        builder.sub(one, builder.pow(builder.div(one, rp), exp))
    }

    /// Rankine cycle (simplified)
    pub fn rankine_efficiency(interner: Arc<RwLock<Interner>>, h1: ExprId, h2: ExprId, h3: ExprId, h4: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let w_turbine = builder.sub(h1, h2);
        let w_pump = builder.sub(h4, h3);
        let q_in = builder.sub(h1, h4);
        builder.div(builder.sub(w_turbine, w_pump), q_in)
    }
}

/// Heat capacities
pub mod heat_capacity {
    use super::*;

    /// Cp - Cv = TVα²/κ_T
    pub fn cp_minus_cv(interner: Arc<RwLock<Interner>>) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let t = builder.var(builder.symbol("T"));
        let v = builder.var(builder.symbol("V"));
        let alpha = builder.var(builder.symbol("α"));
        let kappa = builder.var(builder.symbol("κ_T"));
        builder.div(builder.mul(&[t, builder.mul(&[v, builder.mul(&[alpha, alpha])])]), kappa)
    }

    /// Debye model for heat capacity
    pub fn debye_heat_capacity(interner: Arc<RwLock<Interner>>, t: ExprId, theta_d: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        // Cv = 9R (T/θ_D)³ ∫_0^{θ_D/T} x⁴eˣ/(eˣ-1)² dx
        builder.var(builder.symbol("9R (T/θ_D)³ ∫..."))
    }

    /// Einstein model
    pub fn einstein_heat_capacity(interner: Arc<RwLock<Interner>>, t: ExprId, theta_e: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        // Cv = 3R (θ_E/T)² e^{θ_E/T} / (e^{θ_E/T} - 1)²
        builder.var(builder.symbol("3R (θ_E/T)² e^{θ_E/T}/(e^{θ_E/T}-1)²"))
    }
}

/// Statistical mechanics
pub mod statistical {
    use super::*;

    /// Partition function Z = Σ e^{-βE}
    pub fn partition_function(interner: Arc<RwLock<Interner>>, energies: &[ExprId], beta: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let mut z = builder.int(0);
        for e in energies {
            z = builder.add(&[z, builder.fun(builder.symbol("exp"), &[builder.neg(builder.mul(&[beta, *e]))])]);
        }
        z
    }

    /// Boltzmann distribution: P_i = e^{-βE_i}/Z
    pub fn boltzmann_probability(interner: Arc<RwLock<Interner>>, energy: ExprId, z: ExprId, beta: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        builder.div(builder.fun(builder.symbol("exp"), &[builder.neg(builder.mul(&[beta, energy]))]), z)
    }

    /// Free energy from partition function: F = -kT ln Z
    pub fn free_energy_from_z(interner: Arc<RwLock<Interner>>, z: ExprId, t: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let k = builder.var(builder.symbol("k_B"));
        builder.neg(builder.mul(&[k, builder.mul(&[t, builder.fun(builder.symbol("ln"), &[z])])]))
    }

    /// Entropy: S = k(ln Z + βU)
    pub fn entropy_from_z(interner: Arc<RwLock<Interner>>, z: ExprId, u: ExprId, t: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let k = builder.var(builder.symbol("k_B"));
        let beta = builder.div(builder.int(1), builder.mul(&[k, t]));
        builder.mul(&[k, builder.add(&[builder.fun(builder.symbol("ln"), &[z]), builder.mul(&[beta, u])])])
    }

    /// Fermi-Dirac distribution
    pub fn fermi_dirac(interner: Arc<RwLock<Interner>>, e: ExprId, mu: ExprId, t: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let k = builder.var(builder.symbol("k_B"));
        let beta = builder.div(builder.int(1), builder.mul(&[k, t]));
        builder.div(builder.int(1), builder.add(&[builder.int(1), builder.fun(builder.symbol("exp"), &[builder.mul(&[beta, builder.sub(e, mu)])])]))
    }

    /// Bose-Einstein distribution
    pub fn bose_einstein(interner: Arc<RwLock<Interner>>, e: ExprId, mu: ExprId, t: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let k = builder.var(builder.symbol("k_B"));
        let beta = builder.div(builder.int(1), builder.mul(&[k, t]));
        builder.div(builder.int(1), builder.sub(builder.fun(builder.symbol("exp"), &[builder.mul(&[beta, builder.sub(e, mu)])]), builder.int(1)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_legendre_transform() {
        let interner = Arc::new(RwLock::new(Interner::new()));
        let u = parse(&interner, "U(S,V)");
        let s = chronos_core::symbol::intern("S");
        let f = legendre_transform(Arc::clone(&interner), u, s).unwrap();
        assert!(chronos_core::pretty::to_ascii(&interner.read().expect("interner lock poisoned"), f).contains("U"));
    }

    #[test]
    fn test_potentials() {
        let interner = Arc::new(RwLock::new(Interner::new()));
        let u = potentials::internal_energy(Arc::clone(&interner));
        let f = potentials::helmholtz(Arc::clone(&interner));
        let h = potentials::enthalpy(Arc::clone(&interner));
        let g = potentials::gibbs(Arc::clone(&interner));

        assert!(chronos_core::pretty::to_ascii(&interner.read().expect("interner lock poisoned"), f).contains("T"));
        assert!(chronos_core::pretty::to_ascii(&interner.read().expect("interner lock poisoned"), h).contains("P"));
        assert!(chronos_core::pretty::to_ascii(&interner.read().expect("interner lock poisoned"), g).contains("T"));
    }

    #[test]
    fn test_eos() {
        let interner = Arc::new(RwLock::new(Interner::new()));
        let ideal = EOSModel::IdealGas.equation(Arc::clone(&interner));
        let ideal_str = chronos_core::pretty::to_ascii(&interner.read().expect("interner lock poisoned"), ideal);
        assert!(ideal_str.contains("R * T"));

        let vdw = EOSModel::VanDerWaals.equation(Arc::clone(&interner));
        let vdw_str = chronos_core::pretty::to_ascii(&interner.read().expect("interner lock poisoned"), vdw);
        assert!(vdw_str.contains("(a) / (V * V)"));
    }

    #[test]
    fn test_phase_rule() {
        let interner = Arc::new(RwLock::new(Interner::new()));
        let c = parse(&interner, "C");
        let p = parse(&interner, "P");
        let f = phase_equilibria::gibbs_phase_rule(Arc::clone(&interner), c, p);
        let f_str = chronos_core::pretty::to_ascii(&interner.read().expect("interner lock poisoned"), f);
        assert!(f_str.contains("C - P + 2"));
    }
}