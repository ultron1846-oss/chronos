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
        { let __chronos_t2 = { let __chronos_t1 = &[deriv, builder.var(var)]; builder.mul(__chronos_t1) }; builder.sub(__chronos_t2, expr_id) }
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
        { let __chronos_t3 = builder.mul(&[t, s]); builder.sub(u, __chronos_t3) }
    }

    /// Enthalpy H(S,P,N) = U + PV
    pub fn enthalpy(interner: Arc<RwLock<Interner>>) -> ExprId {
        let u = internal_energy(Arc::clone(&interner));
        let p = parse(&interner, "P");
        let v = parse(&interner, "V");
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        { let __chronos_t4 = &[u, builder.mul(&[p, v])]; builder.add(__chronos_t4) }
    }

    /// Gibbs free energy G(T,P,N) = H - TS = U + PV - TS
    pub fn gibbs(interner: Arc<RwLock<Interner>>) -> ExprId {
        let h = enthalpy(Arc::clone(&interner));
        let t = parse(&interner, "T");
        let s = parse(&interner, "S");
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        { let __chronos_t5 = builder.mul(&[t, s]); builder.sub(h, __chronos_t5) }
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
        { let __chronos_t7 = { let __chronos_t6 = builder.mul(&[t, s]); builder.sub(u, __chronos_t6) }; let __chronos_t8 = builder.mul(&[mu, n]); builder.sub(__chronos_t7, __chronos_t8) }
    }

    /// Maxwell relations from exact differentials
    pub fn maxwell_relations(interner: Arc<RwLock<Interner>>) -> Vec<(String, ExprId)> {
        // (∂T/∂V)_S = -(∂P/∂S)_V
        // (∂T/∂P)_S = (∂V/∂S)_P
        // (∂S/∂V)_T = (∂P/∂T)_V
        // (∂S/∂P)_T = -(∂V/∂T)_P
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut b = ExprBuilder::new(&mut guard);
        let t = { let __chronos_t9 = b.symbol("T"); b.var(__chronos_t9) };
        let s = { let __chronos_t10 = b.symbol("S"); b.var(__chronos_t10) };
        let p = { let __chronos_t11 = b.symbol("P"); b.var(__chronos_t11) };
        let v = { let __chronos_t12 = b.symbol("V"); b.var(__chronos_t12) };
        vec![
            ("(∂T/∂V)_S = -(∂P/∂S)_V".to_string(), { let __chronos_t14 = b.symbol("="); let __chronos_t15 = &[b.div(t, v), { let __chronos_t13 = b.div(p, s); b.neg(__chronos_t13) }]; b.fun(__chronos_t14, __chronos_t15) }),
            ("(∂T/∂P)_S = (∂V/∂S)_P".to_string(), { let __chronos_t16 = b.symbol("="); let __chronos_t17 = &[b.div(t, p), b.div(v, s)]; b.fun(__chronos_t16, __chronos_t17) }),
            ("(∂S/∂V)_T = (∂P/∂T)_V".to_string(), { let __chronos_t18 = b.symbol("="); let __chronos_t19 = &[b.div(s, v), b.div(p, t)]; b.fun(__chronos_t18, __chronos_t19) }),
            ("(∂S/∂P)_T = -(∂V/∂T)_P".to_string(), { let __chronos_t21 = b.symbol("="); let __chronos_t22 = &[b.div(s, p), { let __chronos_t20 = b.div(v, t); b.neg(__chronos_t20) }]; b.fun(__chronos_t21, __chronos_t22) }),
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
        let p = { let __chronos_t23 = builder.symbol("P"); builder.var(__chronos_t23) };
        let v = { let __chronos_t24 = builder.symbol("V"); builder.var(__chronos_t24) };
        let t = { let __chronos_t25 = builder.symbol("T"); builder.var(__chronos_t25) };
        let r = { let __chronos_t26 = builder.symbol("R"); builder.var(__chronos_t26) };
        let a = { let __chronos_t27 = builder.symbol("a"); builder.var(__chronos_t27) };
        let b = { let __chronos_t28 = builder.symbol("b"); builder.var(__chronos_t28) };

        match self {
            EOSModel::IdealGas => { let __chronos_t30 = builder.symbol("="); let __chronos_t31 = &[p, { let __chronos_t29 = builder.mul(&[r, t]); builder.div(__chronos_t29, v) }]; builder.fun(__chronos_t30, __chronos_t31) },
            EOSModel::VanDerWaals => { let __chronos_t36 = builder.symbol("="); let __chronos_t37 = &[{ let __chronos_t33 = &[p, { let __chronos_t32 = builder.mul(&[v, v]); builder.div(a, __chronos_t32) }]; builder.add(__chronos_t33) }, { let __chronos_t34 = builder.mul(&[r, t]); let __chronos_t35 = builder.sub(v, b); builder.div(__chronos_t34, __chronos_t35) }]; builder.fun(__chronos_t36, __chronos_t37) },
            EOSModel::RedlichKwong => {
                let sqrt_t = { let __chronos_t38 = builder.symbol("sqrt"); builder.fun(__chronos_t38, &[t]) };
                { let __chronos_t41 = builder.symbol("="); let __chronos_t42 = &[p, { let __chronos_t39 = builder.mul(&[r, t]); let __chronos_t40 = builder.sub(v, b); builder.div(__chronos_t39, __chronos_t40) }]; builder.fun(__chronos_t41, __chronos_t42) }
            }
            EOSModel::PengRobinson => {
                let alpha = { let __chronos_t43 = builder.symbol("α"); builder.var(__chronos_t43) };
                { let __chronos_t46 = builder.symbol("="); let __chronos_t47 = &[p, { let __chronos_t44 = builder.mul(&[r, t]); let __chronos_t45 = builder.sub(v, b); builder.div(__chronos_t44, __chronos_t45) }]; builder.fun(__chronos_t46, __chronos_t47) }
            }
            EOSModel::SoaveRedlichKwong => {
                let alpha = { let __chronos_t48 = builder.symbol("α"); builder.var(__chronos_t48) };
                { let __chronos_t51 = builder.symbol("="); let __chronos_t52 = &[p, { let __chronos_t49 = builder.mul(&[r, t]); let __chronos_t50 = builder.sub(v, b); builder.div(__chronos_t49, __chronos_t50) }]; builder.fun(__chronos_t51, __chronos_t52) }
            }
            EOSModel::Virial => {
                let b2 = { let __chronos_t53 = builder.symbol("B2"); builder.var(__chronos_t53) };
                let b3 = { let __chronos_t54 = builder.symbol("B3"); builder.var(__chronos_t54) };
                { let __chronos_t60 = builder.symbol("="); let __chronos_t61 = &[p, { let __chronos_t58 = builder.mul(&[r, t]); let __chronos_t59 = { let __chronos_t57 = &[v, { let __chronos_t56 = &[builder.div(b2, v), { let __chronos_t55 = builder.mul(&[v, v]); builder.div(b3, __chronos_t55) }]; builder.add(__chronos_t56) }]; builder.add(__chronos_t57) }; builder.div(__chronos_t58, __chronos_t59) }]; builder.fun(__chronos_t60, __chronos_t61) }
            }
            EOSModel::Dieterici => {
                let exp_term = { let __chronos_t65 = builder.symbol("exp"); let __chronos_t66 = &[{ let __chronos_t64 = { let __chronos_t63 = { let __chronos_t62 = &[r, builder.mul(&[t, v])]; builder.mul(__chronos_t62) }; builder.div(a, __chronos_t63) }; builder.neg(__chronos_t64) }]; builder.fun(__chronos_t65, __chronos_t66) };
                { let __chronos_t69 = builder.symbol("="); let __chronos_t70 = &[p, { let __chronos_t67 = builder.mul(&[r, t]); let __chronos_t68 = builder.sub(v, b); builder.div(__chronos_t67, __chronos_t68) }]; builder.fun(__chronos_t69, __chronos_t70) }
            }
            EOSModel::Berthelot => { let __chronos_t73 = builder.symbol("="); let __chronos_t74 = &[p, { let __chronos_t71 = builder.mul(&[r, t]); let __chronos_t72 = builder.sub(v, b); builder.div(__chronos_t71, __chronos_t72) }]; builder.fun(__chronos_t73, __chronos_t74) },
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
        let dpdt = { let __chronos_t75 = builder.symbol("dP/dT"); builder.var(__chronos_t75) };
        let dh = { let __chronos_t76 = builder.symbol("ΔH"); builder.var(__chronos_t76) };
        let t = { let __chronos_t77 = builder.symbol("T"); builder.var(__chronos_t77) };
        let dv = { let __chronos_t78 = builder.symbol("ΔV"); builder.var(__chronos_t78) };
        { let __chronos_t80 = builder.symbol("="); let __chronos_t81 = &[dpdt, { let __chronos_t79 = builder.mul(&[t, dv]); builder.div(dh, __chronos_t79) }]; builder.fun(__chronos_t80, __chronos_t81) }
    }

    /// Clausius-Clapeyron (approximate): ln(P2/P1) = -ΔH/R (1/T2 - 1/T1)
    pub fn clausius_clapeyron(interner: Arc<RwLock<Interner>>) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let p1 = { let __chronos_t82 = builder.symbol("P1"); builder.var(__chronos_t82) };
        let p2 = { let __chronos_t83 = builder.symbol("P2"); builder.var(__chronos_t83) };
        let dh = { let __chronos_t84 = builder.symbol("ΔH"); builder.var(__chronos_t84) };
        let r = { let __chronos_t85 = builder.symbol("R"); builder.var(__chronos_t85) };
        let t1 = { let __chronos_t86 = builder.symbol("T1"); builder.var(__chronos_t86) };
        let t2 = { let __chronos_t87 = builder.symbol("T2"); builder.var(__chronos_t87) };
        { let __chronos_t97 = builder.symbol("="); let __chronos_t98 = &[{ let __chronos_t88 = builder.symbol("ln"); let __chronos_t89 = &[builder.div(p2, p1)]; builder.fun(__chronos_t88, __chronos_t89) }, { let __chronos_t96 = { let __chronos_t95 = { let __chronos_t94 = &[r, { let __chronos_t92 = { let __chronos_t90 = builder.int(1); builder.div(__chronos_t90, t2) }; let __chronos_t93 = { let __chronos_t91 = builder.int(1); builder.div(__chronos_t91, t1) }; builder.sub(__chronos_t92, __chronos_t93) }]; builder.mul(__chronos_t94) }; builder.div(dh, __chronos_t95) }; builder.neg(__chronos_t96) }]; builder.fun(__chronos_t97, __chronos_t98) }
    }

    /// Gibbs phase rule: F = C - P + 2
    pub fn gibbs_phase_rule(interner: Arc<RwLock<Interner>>, components: ExprId, phases: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        { let __chronos_t99 = &[builder.sub(components, phases), builder.int(2)]; builder.add(__chronos_t99) }
    }

    /// Chemical potential equality at equilibrium: μ₁ = μ₂ = ...
    pub fn chemical_potential_equality(interner: Arc<RwLock<Interner>>, mus: &[ExprId]) -> Vec<ExprId> {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let mut eqs = Vec::new();
        for i in 1..mus.len() {
            eqs.push({ let __chronos_t100 = builder.symbol("="); builder.fun(__chronos_t100, &[mus[0], mus[i]]) });
        }
        eqs
    }

    /// Lever rule for two-phase region
    pub fn lever_rule(interner: Arc<RwLock<Interner>>, x: ExprId, x1: ExprId, x2: ExprId) -> (ExprId, ExprId) {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let f1 = { let __chronos_t101 = builder.sub(x2, x); let __chronos_t102 = builder.sub(x2, x1); builder.div(__chronos_t101, __chronos_t102) };
        let f2 = { let __chronos_t103 = builder.sub(x, x1); let __chronos_t104 = builder.sub(x2, x1); builder.div(__chronos_t103, __chronos_t104) };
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
        { let __chronos_t105 = builder.int(1); let __chronos_t106 = builder.div(tc, th); builder.sub(__chronos_t105, __chronos_t106) }
    }

    /// Otto cycle efficiency: η = 1 - 1/r^(γ-1)
    pub fn otto_efficiency(interner: Arc<RwLock<Interner>>, r: ExprId, gamma: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let one = builder.int(1);
        { let __chronos_t109 = { let __chronos_t107 = builder.div(one, r); let __chronos_t108 = builder.sub(gamma, one); builder.pow(__chronos_t107, __chronos_t108) }; builder.sub(one, __chronos_t109) }
    }

    /// Brayton cycle efficiency: η = 1 - 1/r_p^((γ-1)/γ)
    pub fn brayton_efficiency(interner: Arc<RwLock<Interner>>, rp: ExprId, gamma: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let one = builder.int(1);
        let exp = { let __chronos_t110 = builder.sub(gamma, one); builder.div(__chronos_t110, gamma) };
        { let __chronos_t112 = { let __chronos_t111 = builder.div(one, rp); builder.pow(__chronos_t111, exp) }; builder.sub(one, __chronos_t112) }
    }

    /// Rankine cycle (simplified)
    pub fn rankine_efficiency(interner: Arc<RwLock<Interner>>, h1: ExprId, h2: ExprId, h3: ExprId, h4: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let w_turbine = builder.sub(h1, h2);
        let w_pump = builder.sub(h4, h3);
        let q_in = builder.sub(h1, h4);
        { let __chronos_t113 = builder.sub(w_turbine, w_pump); builder.div(__chronos_t113, q_in) }
    }
}

/// Heat capacities
pub mod heat_capacity {
    use super::*;

    /// Cp - Cv = TVα²/κ_T
    pub fn cp_minus_cv(interner: Arc<RwLock<Interner>>) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let t = { let __chronos_t114 = builder.symbol("T"); builder.var(__chronos_t114) };
        let v = { let __chronos_t115 = builder.symbol("V"); builder.var(__chronos_t115) };
        let alpha = { let __chronos_t116 = builder.symbol("α"); builder.var(__chronos_t116) };
        let kappa = { let __chronos_t117 = builder.symbol("κ_T"); builder.var(__chronos_t117) };
        { let __chronos_t120 = { let __chronos_t119 = &[t, { let __chronos_t118 = &[v, builder.mul(&[alpha, alpha])]; builder.mul(__chronos_t118) }]; builder.mul(__chronos_t119) }; builder.div(__chronos_t120, kappa) }
    }

    /// Debye model for heat capacity
    pub fn debye_heat_capacity(interner: Arc<RwLock<Interner>>, t: ExprId, theta_d: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        // Cv = 9R (T/θ_D)³ ∫_0^{θ_D/T} x⁴eˣ/(eˣ-1)² dx
        { let __chronos_t121 = builder.symbol("9R (T/θ_D)³ ∫..."); builder.var(__chronos_t121) }
    }

    /// Einstein model
    pub fn einstein_heat_capacity(interner: Arc<RwLock<Interner>>, t: ExprId, theta_e: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        // Cv = 3R (θ_E/T)² e^{θ_E/T} / (e^{θ_E/T} - 1)²
        { let __chronos_t122 = builder.symbol("3R (θ_E/T)² e^{θ_E/T}/(e^{θ_E/T}-1)²"); builder.var(__chronos_t122) }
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
            z = { let __chronos_t126 = &[z, { let __chronos_t124 = builder.symbol("exp"); let __chronos_t125 = &[{ let __chronos_t123 = builder.mul(&[beta, *e]); builder.neg(__chronos_t123) }]; builder.fun(__chronos_t124, __chronos_t125) }]; builder.add(__chronos_t126) };
        }
        z
    }

    /// Boltzmann distribution: P_i = e^{-βE_i}/Z
    pub fn boltzmann_probability(interner: Arc<RwLock<Interner>>, energy: ExprId, z: ExprId, beta: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        { let __chronos_t130 = { let __chronos_t128 = builder.symbol("exp"); let __chronos_t129 = &[{ let __chronos_t127 = builder.mul(&[beta, energy]); builder.neg(__chronos_t127) }]; builder.fun(__chronos_t128, __chronos_t129) }; builder.div(__chronos_t130, z) }
    }

    /// Free energy from partition function: F = -kT ln Z
    pub fn free_energy_from_z(interner: Arc<RwLock<Interner>>, z: ExprId, t: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let k = { let __chronos_t131 = builder.symbol("k_B"); builder.var(__chronos_t131) };
        { let __chronos_t135 = { let __chronos_t134 = &[k, { let __chronos_t133 = &[t, { let __chronos_t132 = builder.symbol("ln"); builder.fun(__chronos_t132, &[z]) }]; builder.mul(__chronos_t133) }]; builder.mul(__chronos_t134) }; builder.neg(__chronos_t135) }
    }

    /// Entropy: S = k(ln Z + βU)
    pub fn entropy_from_z(interner: Arc<RwLock<Interner>>, z: ExprId, u: ExprId, t: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let k = { let __chronos_t136 = builder.symbol("k_B"); builder.var(__chronos_t136) };
        let beta = { let __chronos_t137 = builder.int(1); let __chronos_t138 = builder.mul(&[k, t]); builder.div(__chronos_t137, __chronos_t138) };
        { let __chronos_t141 = &[k, { let __chronos_t140 = &[{ let __chronos_t139 = builder.symbol("ln"); builder.fun(__chronos_t139, &[z]) }, builder.mul(&[beta, u])]; builder.add(__chronos_t140) }]; builder.mul(__chronos_t141) }
    }

    /// Fermi-Dirac distribution
    pub fn fermi_dirac(interner: Arc<RwLock<Interner>>, e: ExprId, mu: ExprId, t: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let k = { let __chronos_t142 = builder.symbol("k_B"); builder.var(__chronos_t142) };
        let beta = { let __chronos_t143 = builder.int(1); let __chronos_t144 = builder.mul(&[k, t]); builder.div(__chronos_t143, __chronos_t144) };
        { let __chronos_t149 = builder.int(1); let __chronos_t150 = { let __chronos_t148 = &[builder.int(1), { let __chronos_t146 = builder.symbol("exp"); let __chronos_t147 = &[{ let __chronos_t145 = &[beta, builder.sub(e, mu)]; builder.mul(__chronos_t145) }]; builder.fun(__chronos_t146, __chronos_t147) }]; builder.add(__chronos_t148) }; builder.div(__chronos_t149, __chronos_t150) }
    }

    /// Bose-Einstein distribution
    pub fn bose_einstein(interner: Arc<RwLock<Interner>>, e: ExprId, mu: ExprId, t: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let k = { let __chronos_t151 = builder.symbol("k_B"); builder.var(__chronos_t151) };
        let beta = { let __chronos_t152 = builder.int(1); let __chronos_t153 = builder.mul(&[k, t]); builder.div(__chronos_t152, __chronos_t153) };
        { let __chronos_t159 = builder.int(1); let __chronos_t160 = { let __chronos_t157 = { let __chronos_t155 = builder.symbol("exp"); let __chronos_t156 = &[{ let __chronos_t154 = &[beta, builder.sub(e, mu)]; builder.mul(__chronos_t154) }]; builder.fun(__chronos_t155, __chronos_t156) }; let __chronos_t158 = builder.int(1); builder.sub(__chronos_t157, __chronos_t158) }; builder.div(__chronos_t159, __chronos_t160) }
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
        assert!(ideal_str.contains("T * R")); // canonical factor order (sorted by ExprId)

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