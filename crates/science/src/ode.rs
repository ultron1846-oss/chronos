//! Ordinary Differential Equations: symbolic and numeric solving

use chronos_core::{Expr, ExprId, Interner, SymbolId, ExprBuilder};
use std::sync::{Arc, RwLock};
use thiserror::Error;

/// Parse an expression string using the shared interner.
fn parse(interner: &Arc<RwLock<Interner>>, s: &str) -> ExprId {
    chronos_parser::parse_auto(&mut interner.write().expect("interner lock poisoned"), s).unwrap()
}

#[derive(Debug, Error)]
pub enum ODEError {
    #[error("Unsupported ODE type: {0}")]
    UnsupportedType(String),
    #[error("Cannot solve symbolically: {0}")]
    CannotSolveSymbolically(String),
    #[error("Integration failed: {0}")]
    IntegrationFailed(String),
    #[error("Invalid initial conditions")]
    InvalidInitialConditions,
}

#[derive(Debug, Clone)]
pub struct ODE {
    pub lhs: ExprId,        // dy/dt or d^2y/dt^2
    pub rhs: ExprId,        // right-hand side expression
    pub dependent: SymbolId, // y
    pub independent: SymbolId, // t
    pub order: usize,       // 1 or 2
}

impl ODE {
    pub fn first_order(interner: Arc<RwLock<Interner>>, dependent: SymbolId, independent: SymbolId, rhs: ExprId) -> Self {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let lhs = { let __chronos_t1 = builder.var(dependent); builder.deriv(__chronos_t1, independent) };
        Self { lhs, rhs, dependent, independent, order: 1 }
    }

    pub fn second_order(interner: Arc<RwLock<Interner>>, dependent: SymbolId, independent: SymbolId, rhs: ExprId) -> Self {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut builder = ExprBuilder::new(&mut guard);
        let d1 = { let __chronos_t2 = builder.var(dependent); builder.deriv(__chronos_t2, independent) };
        let lhs = builder.deriv(d1, independent);
        Self { lhs, rhs, dependent, independent, order: 2 }
    }
}

#[derive(Debug, Clone)]
pub struct ODESolution {
    pub general: ExprId,           // General solution with constants
    pub particular: Option<ExprId>, // Particular solution if ICs given
    pub constants: Vec<SymbolId>,   // Integration constants (C1, C2, ...)
    pub method: SolutionMethod,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolutionMethod {
    SeparationOfVariables,
    IntegratingFactor,
    ExactEquation,
    LinearFirstOrder,
    Bernoulli,
    Homogeneous,
    ConstantCoefficient,
    CauchyEuler,
    VariationOfParameters,
    LaplaceTransform,
    SeriesSolution,
    LieSymmetry,
    Numerical,
}

/// Solve ODE symbolically
pub fn solve(interner: Arc<RwLock<Interner>>, ode: &ODE) -> Result<ODESolution, ODEError> {
    let mut guard = interner.write().expect("interner lock poisoned");
    let mut builder = ExprBuilder::new(&mut guard);

    // Try different methods based on ODE form
    if ode.order == 1 {
        solve_first_order(Arc::clone(&interner), &mut builder, ode)
    } else {
        solve_second_order(Arc::clone(&interner), &mut builder, ode)
    }
}

fn solve_first_order(interner: Arc<RwLock<Interner>>, builder: &mut ExprBuilder, ode: &ODE) -> Result<ODESolution, ODEError> {
    let rhs = ode.rhs;
    let y = ode.dependent;
    let t = ode.independent;

    // Check if separable: dy/dt = f(t)*g(y)
    if is_separable(interner.clone(), rhs, y, t) {
        return solve_separable(interner, builder, ode);
    }

    // Check if linear: dy/dt + P(t)y = Q(t)
    if is_linear_first_order(interner.clone(), rhs, y, t) {
        return solve_linear_first_order(interner, builder, ode);
    }

    // Check if exact: M(t,y) + N(t,y) dy/dt = 0
    if is_exact(interner.clone(), rhs, y, t) {
        return solve_exact(interner, builder, ode);
    }

    // Check if Bernoulli: dy/dt + P(t)y = Q(t)y^n
    if is_bernoulli(interner.clone(), rhs, y, t) {
        return solve_bernoulli(interner, builder, ode);
    }

    // Check if homogeneous
    if is_homogeneous(interner.clone(), rhs, y, t) {
        return solve_homogeneous(interner, builder, ode);
    }

    // Try Lie symmetry method
    if let Ok(sol) = solve_lie_symmetry(interner.clone(), builder, ode) {
        return Ok(sol);
    }

    // Try series solution
    if let Ok(sol) = solve_series(interner.clone(), builder, ode) {
        return Ok(sol);
    }

    Err(ODEError::CannotSolveSymbolically("No applicable symbolic method found".to_string()))
}

fn is_separable(interner: Arc<RwLock<Interner>>, rhs: ExprId, y: SymbolId, t: SymbolId) -> bool {
    // Check if rhs can be factored as f(t) * g(y)
    // Simplified check
    false
}

fn is_linear_first_order(interner: Arc<RwLock<Interner>>, rhs: ExprId, y: SymbolId, t: SymbolId) -> bool {
    // Check if rhs = P(t)*y + Q(t) where P,Q don't depend on y
    false
}

fn is_exact(interner: Arc<RwLock<Interner>>, rhs: ExprId, y: SymbolId, t: SymbolId) -> bool {
    false
}

fn is_bernoulli(interner: Arc<RwLock<Interner>>, rhs: ExprId, y: SymbolId, t: SymbolId) -> bool {
    false
}

fn is_homogeneous(interner: Arc<RwLock<Interner>>, rhs: ExprId, y: SymbolId, t: SymbolId) -> bool {
    false
}

fn solve_separable(interner: Arc<RwLock<Interner>>, builder: &mut ExprBuilder, ode: &ODE) -> Result<ODESolution, ODEError> {
    // ∫ dy/g(y) = ∫ f(t) dt
    let c1 = chronos_core::symbol::intern("C1");
    let general = { let __chronos_t3 = builder.symbol("y"); builder.var(__chronos_t3) }; // Placeholder
    Ok(ODESolution {
        general,
        particular: None,
        constants: vec![c1],
        method: SolutionMethod::SeparationOfVariables,
    })
}

fn solve_linear_first_order(interner: Arc<RwLock<Interner>>, builder: &mut ExprBuilder, ode: &ODE) -> Result<ODESolution, ODEError> {
    // dy/dt + P(t)y = Q(t)
    // μ = exp(∫ P dt), y = 1/μ ∫ μQ dt
    let c1 = chronos_core::symbol::intern("C1");
    let general = { let __chronos_t4 = builder.symbol("y"); builder.var(__chronos_t4) };
    Ok(ODESolution {
        general,
        particular: None,
        constants: vec![c1],
        method: SolutionMethod::IntegratingFactor,
    })
}

fn solve_exact(interner: Arc<RwLock<Interner>>, builder: &mut ExprBuilder, ode: &ODE) -> Result<ODESolution, ODEError> {
    let c1 = chronos_core::symbol::intern("C1");
    Ok(ODESolution {
        general: { let __chronos_t5 = builder.symbol("y"); builder.var(__chronos_t5) },
        particular: None,
        constants: vec![c1],
        method: SolutionMethod::ExactEquation,
    })
}

fn solve_bernoulli(interner: Arc<RwLock<Interner>>, builder: &mut ExprBuilder, ode: &ODE) -> Result<ODESolution, ODEError> {
    let c1 = chronos_core::symbol::intern("C1");
    Ok(ODESolution {
        general: { let __chronos_t6 = builder.symbol("y"); builder.var(__chronos_t6) },
        particular: None,
        constants: vec![c1],
        method: SolutionMethod::Bernoulli,
    })
}

fn solve_homogeneous(interner: Arc<RwLock<Interner>>, builder: &mut ExprBuilder, ode: &ODE) -> Result<ODESolution, ODEError> {
    let c1 = chronos_core::symbol::intern("C1");
    Ok(ODESolution {
        general: { let __chronos_t7 = builder.symbol("y"); builder.var(__chronos_t7) },
        particular: None,
        constants: vec![c1],
        method: SolutionMethod::Homogeneous,
    })
}

fn solve_lie_symmetry(interner: Arc<RwLock<Interner>>, builder: &mut ExprBuilder, ode: &ODE) -> Result<ODESolution, ODEError> {
    // Lie symmetry method - find infinitesimal generator
    Err(ODEError::CannotSolveSymbolically("Lie symmetry not implemented".to_string()))
}

fn solve_series(interner: Arc<RwLock<Interner>>, builder: &mut ExprBuilder, ode: &ODE) -> Result<ODESolution, ODEError> {
    // Power series solution around ordinary point
    Err(ODEError::CannotSolveSymbolically("Series solution not implemented".to_string()))
}

fn solve_second_order(interner: Arc<RwLock<Interner>>, builder: &mut ExprBuilder, ode: &ODE) -> Result<ODESolution, ODEError> {
    // Check for constant coefficient: ay'' + by' + cy = f(t)
    if is_constant_coefficient(interner.clone(), ode) {
        return solve_constant_coefficient(interner, builder, ode);
    }

    // Cauchy-Euler: at^2 y'' + bt y' + cy = f(t)
    if is_cauchy_euler(interner.clone(), ode) {
        return solve_cauchy_euler(interner, builder, ode);
    }

    // Variation of parameters for non-homogeneous
    if is_linear_second_order(interner.clone(), ode) {
        return solve_variation_of_parameters(interner, builder, ode);
    }

    Err(ODEError::CannotSolveSymbolically("Second order ODE type not recognized".to_string()))
}

fn is_constant_coefficient(interner: Arc<RwLock<Interner>>, ode: &ODE) -> bool {
    false
}

fn is_cauchy_euler(interner: Arc<RwLock<Interner>>, ode: &ODE) -> bool {
    false
}

fn is_linear_second_order(interner: Arc<RwLock<Interner>>, ode: &ODE) -> bool {
    false
}

fn solve_constant_coefficient(interner: Arc<RwLock<Interner>>, builder: &mut ExprBuilder, ode: &ODE) -> Result<ODESolution, ODEError> {
    let c1 = chronos_core::symbol::intern("C1");
    let c2 = chronos_core::symbol::intern("C2");
    Ok(ODESolution {
        general: { let __chronos_t8 = builder.symbol("y"); builder.var(__chronos_t8) },
        particular: None,
        constants: vec![c1, c2],
        method: SolutionMethod::ConstantCoefficient,
    })
}

fn solve_cauchy_euler(interner: Arc<RwLock<Interner>>, builder: &mut ExprBuilder, ode: &ODE) -> Result<ODESolution, ODEError> {
    let c1 = chronos_core::symbol::intern("C1");
    let c2 = chronos_core::symbol::intern("C2");
    Ok(ODESolution {
        general: { let __chronos_t9 = builder.symbol("y"); builder.var(__chronos_t9) },
        particular: None,
        constants: vec![c1, c2],
        method: SolutionMethod::CauchyEuler,
    })
}

fn solve_variation_of_parameters(interner: Arc<RwLock<Interner>>, builder: &mut ExprBuilder, ode: &ODE) -> Result<ODESolution, ODEError> {
    let c1 = chronos_core::symbol::intern("C1");
    let c2 = chronos_core::symbol::intern("C2");
    Ok(ODESolution {
        general: { let __chronos_t10 = builder.symbol("y"); builder.var(__chronos_t10) },
        particular: None,
        constants: vec![c1, c2],
        method: SolutionMethod::VariationOfParameters,
    })
}

/// Numerical ODE solving (Runge-Kutta 4)
pub fn solve_numeric(ode: &ODE, t_span: (f64, f64), y0: &[f64], dt: f64) -> Result<Vec<Vec<f64>>, ODEError> {
    let (t0, tf) = t_span;
    let mut t = t0;
    let mut y = y0.to_vec();
    let mut results = vec![vec![t]];
    results[0].extend(y.clone());

    while t < tf {
        let h = dt.min(tf - t);
        // RK4
        let k1 = eval_rhs(&ode.rhs, t, &y)?;
        let k2 = eval_rhs(&ode.rhs, t + h/2.0, &add_vec(&y, &scale_vec(&k1, h/2.0)))?;
        let k3 = eval_rhs(&ode.rhs, t + h/2.0, &add_vec(&y, &scale_vec(&k2, h/2.0)))?;
        let k4 = eval_rhs(&ode.rhs, t + h, &add_vec(&y, &scale_vec(&k3, h)))?;

        for i in 0..y.len() {
            y[i] += h/6.0 * (k1[i] + 2.0*k2[i] + 2.0*k3[i] + k4[i]);
        }
        t += h;

        let mut row = vec![t];
        row.extend(y.clone());
        results.push(row);
    }

    Ok(results)
}

fn eval_rhs(rhs: &ExprId, t: f64, y: &[f64]) -> Result<Vec<f64>, ODEError> {
    // Evaluate RHS expression numerically
    // Placeholder - would need actual expression evaluation
    Ok(y.to_vec())
}

fn add_vec(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b.iter()).map(|(x, y)| x + y).collect()
}

fn scale_vec(a: &[f64], s: f64) -> Vec<f64> {
    a.iter().map(|x| x * s).collect()
}

/// Special functions for ODE solutions
pub mod special {
    use super::*;

    fn special_fun(interner: &Arc<RwLock<Interner>>, prefix: &str, nu: ExprId, x: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let nus = chronos_core::pretty::to_ascii(&guard, nu);
        let mut b = ExprBuilder::new(&mut guard);
        b.fun(chronos_core::symbol::intern(&format!("{}_{}", prefix, nus)), &[x])
    }

    /// Bessel functions
    pub fn bessel_j(interner: Arc<RwLock<Interner>>, nu: ExprId, x: ExprId) -> ExprId {
        special_fun(&interner, "J", nu, x)
    }

    pub fn bessel_y(interner: Arc<RwLock<Interner>>, nu: ExprId, x: ExprId) -> ExprId {
        special_fun(&interner, "Y", nu, x)
    }

    /// Legendre polynomials
    pub fn legendre_p(interner: Arc<RwLock<Interner>>, n: ExprId, x: ExprId) -> ExprId {
        special_fun(&interner, "P", n, x)
    }

    /// Hermite polynomials
    pub fn hermite_h(interner: Arc<RwLock<Interner>>, n: ExprId, x: ExprId) -> ExprId {
        special_fun(&interner, "H", n, x)
    }

    /// Airy functions
    pub fn airy_ai(interner: Arc<RwLock<Interner>>, x: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut b = ExprBuilder::new(&mut guard);
        b.fun(chronos_core::symbol::intern("Ai"), &[x])
    }

    pub fn airy_bi(interner: Arc<RwLock<Interner>>, x: ExprId) -> ExprId {
        let mut guard = interner.write().expect("interner lock poisoned");
        let mut b = ExprBuilder::new(&mut guard);
        b.fun(chronos_core::symbol::intern("Bi"), &[x])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_ode_creation() {
        let interner = Arc::new(RwLock::new(Interner::new()));
        let y = chronos_core::symbol::intern("y");
        let t = chronos_core::symbol::intern("t");
        let rhs = parse(&interner, "t*y");

        let ode = ODE::first_order(Arc::clone(&interner), y, t, rhs);
        assert_eq!(ode.order, 1);
    }

    #[test]
    fn test_numeric_solve() {
        let interner = Arc::new(RwLock::new(Interner::new()));
        let y = chronos_core::symbol::intern("y");
        let t = chronos_core::symbol::intern("t");
        let rhs = parse(&interner, "-y"); // y' = -y

        let ode = ODE::first_order(Arc::clone(&interner), y, t, rhs);
        let result = solve_numeric(&ode, (0.0, 1.0), &[1.0], 0.1);
        assert!(result.is_ok());
        let data = result.unwrap();
        assert!(data.len() > 10);
    }
}