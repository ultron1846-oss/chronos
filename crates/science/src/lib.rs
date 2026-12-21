//! Science domain reasoning for Chronos symbolic AI
//!
//! Domain-specific engines for:
//! - Dimensional analysis: catches unit errors before they catch you
//! - Unit conversion: SI, imperial, natural units, you name it
//! - Physics laws: F=ma, E=mc², Schrödinger, Maxwell, etc.
//! - Chemistry: equation balancing, equilibrium, stoichiometry
//! - ODEs: symbolic and numeric solvers
//! - Quantum: commutators, perturbation theory, bra-ket
//! - Thermodynamics: Legendre transforms, equations of state
//!
//! Joke: Science is just applied math. Math is just applied logic.
//! Logic is just applied philosophy. Philosophy is just applied confusion.

pub mod dimensional;
pub mod units;
pub mod physics;
pub mod chemistry;
pub mod ode;
pub mod quantum;
pub mod thermodynamics;

use chronos_core::{Expr, ExprId, Interner, SymbolId, SymbolTable};
use std::sync::{Arc, RwLock};

/// Science engine for domain-specific reasoning
///
/// Aggregates all domain engines. Use this as the main entry point
/// for physics/chemistry/engineering problems.
pub struct ScienceEngine {
    interner: Arc<RwLock<Interner>>,
    dim_engine: dimensional::DimensionalAnalysis,
    unit_system: units::UnitSystem,
    physics_laws: physics::PhysicsLaws,
    chemistry_db: chemistry::ChemistryDatabase,
}

impl ScienceEngine {
    pub fn new(interner: Arc<RwLock<Interner>>) -> Self {
        let dim_engine = dimensional::DimensionalAnalysis::new(Arc::clone(&interner));
        let unit_system = units::UnitSystem::si();
        let physics_laws = physics::PhysicsLaws::new(Arc::clone(&interner));
        let chemistry_db = chemistry::ChemistryDatabase::new(Arc::clone(&interner));

        Self {
            interner,
            dim_engine,
            unit_system,
            physics_laws,
            chemistry_db,
        }
    }

    /// Perform dimensional analysis on an expression
    ///
    /// Returns the dimensions (L, M, T, etc.) of the expression.
    /// Useful for catching errors: if force has dimensions of velocity, something's wrong.
    pub fn analyze_dimensions(&self, expr_id: ExprId) -> dimensional::DimensionResult {
        self.dim_engine.analyze(expr_id)
    }

    /// Convert between units
    pub fn convert_units(&self, value: f64, from: &str, to: &str) -> Result<f64, units::UnitError> {
        self.unit_system.convert(value, from, to)
    }

    /// Apply physics law (e.g., "f=ma", "e=mc^2")
    ///
    /// Looks up the law by name, substitutes variables, returns result.
    pub fn apply_physics_law(&self, law_name: &str, vars: &[(&str, ExprId)]) -> Result<ExprId, physics::PhysicsError> {
        self.physics_laws.apply(law_name, vars)
    }

    /// Balance chemical equation
    ///
    /// Given reactants and products as strings (e.g., "H2", "O2"), returns
    /// balanced stoichiometric coefficients.
    pub fn balance_equation(&self, reactants: &[&str], products: &[&str]) -> Result<chemistry::BalancedEquation, chemistry::ChemistryError> {
        self.chemistry_db.balance(reactants, products)
    }

    /// Compute equilibrium constant
    pub fn equilibrium_constant(&self, reaction: &str, temperature: f64) -> Result<f64, chemistry::ChemistryError> {
        self.chemistry_db.equilibrium_constant(reaction, temperature)
    }

    /// Solve ODE symbolically
    pub fn solve_ode(&self, ode: &ode::ODE) -> Result<ode::ODESolution, ode::ODEError> {
        ode::solve(self.interner.clone(), ode)
    }

    /// Solve ODE numerically
    pub fn solve_ode_numeric(&self, ode: &ode::ODE, t_span: (f64, f64), y0: &[f64], dt: f64) -> Result<Vec<Vec<f64>>, ode::ODEError> {
        ode::solve_numeric(ode, t_span, y0, dt)
    }

    /// Quantum mechanical commutator [A, B] = AB - BA
    pub fn commutator(&self, a: ExprId, b: ExprId) -> ExprId {
        quantum::commutator(self.interner.clone(), a, b)
    }

    /// Perturbation theory
    pub fn perturbation_energy(&self, h0: ExprId, v: ExprId, n: usize) -> Result<ExprId, quantum::QuantumError> {
        quantum::perturbation_energy(self.interner.clone(), h0, v, n)
    }

    /// Thermodynamic Legendre transform
    pub fn legendre_transform(&self, expr_id: ExprId, var: SymbolId) -> Result<ExprId, thermodynamics::ThermoError> {
        thermodynamics::legendre_transform(self.interner.clone(), expr_id, var)
    }

    /// Equation of state
    pub fn equation_of_state(&self, model: thermodynamics::EOSModel, vars: &[(SymbolId, f64)]) -> Result<f64, thermodynamics::ThermoError> {
        thermodynamics::equation_of_state(model, vars)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_science_engine_creation() {
        let interner = Arc::new(RwLock::new(Interner::new()));
        let engine = ScienceEngine::new(interner);
        // Basic creation test
    }
}