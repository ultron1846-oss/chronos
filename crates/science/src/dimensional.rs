//! Dimensional analysis engine

use chronos_core::{Expr, ExprId, Interner, SymbolId, SymbolTable};
use std::collections::HashMap;
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BaseDimension {
    Length,
    Mass,
    Time,
    ElectricCurrent,
    Temperature,
    AmountOfSubstance,
    LuminousIntensity,
    Dimensionless,
}

impl BaseDimension {
    pub fn symbol(&self) -> &'static str {
        match self {
            BaseDimension::Length => "L",
            BaseDimension::Mass => "M",
            BaseDimension::Time => "T",
            BaseDimension::ElectricCurrent => "I",
            BaseDimension::Temperature => "Θ",
            BaseDimension::AmountOfSubstance => "N",
            BaseDimension::LuminousIntensity => "J",
            BaseDimension::Dimensionless => "1",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Dimension {
    powers: HashMap<BaseDimension, i32>,
}

impl Dimension {
    pub fn new() -> Self {
        Self { powers: HashMap::new() }
    }

    pub fn dimensionless() -> Self {
        Self::new()
    }

    pub fn length() -> Self {
        let mut d = Self::new();
        d.powers.insert(BaseDimension::Length, 1);
        d
    }

    pub fn mass() -> Self {
        let mut d = Self::new();
        d.powers.insert(BaseDimension::Mass, 1);
        d
    }

    pub fn time() -> Self {
        let mut d = Self::new();
        d.powers.insert(BaseDimension::Time, 1);
        d
    }

    pub fn from_powers(powers: HashMap<BaseDimension, i32>) -> Self {
        let mut cleaned = powers;
        cleaned.retain(|_, &mut v| v != 0);
        Self { powers: cleaned }
    }

    pub fn power(&self, dim: BaseDimension) -> i32 {
        *self.powers.get(&dim).unwrap_or(&0)
    }

    pub fn set_power(&mut self, dim: BaseDimension, power: i32) {
        if power == 0 {
            self.powers.remove(&dim);
        } else {
            self.powers.insert(dim, power);
        }
    }

    pub fn mul(&self, other: &Dimension) -> Dimension {
        let mut result = self.clone();
        for (dim, power) in &other.powers {
            *result.powers.entry(*dim).or_insert(0) += power;
        }
        result.normalize()
    }

    pub fn div(&self, other: &Dimension) -> Dimension {
        let mut result = self.clone();
        for (dim, power) in &other.powers {
            *result.powers.entry(*dim).or_insert(0) -= power;
        }
        result.normalize()
    }

    pub fn pow(&self, exp: i32) -> Dimension {
        if exp == 0 {
            return Dimension::dimensionless();
        }
        let mut result = Dimension::new();
        for (dim, power) in &self.powers {
            result.powers.insert(*dim, power * exp);
        }
        result.normalize()
    }

    fn normalize(&mut self) -> Dimension {
        self.powers.retain(|_, &mut v| v != 0);
        self.clone()
    }

    pub fn is_dimensionless(&self) -> bool {
        self.powers.is_empty()
    }

    pub fn to_string(&self) -> String {
        if self.is_dimensionless() {
            return "1".to_string();
        }
        let mut parts: Vec<String> = self.powers.iter()
            .map(|(dim, power)| {
                if *power == 1 {
                    dim.symbol().to_string()
                } else {
                    format!("{}^{}", dim.symbol(), power)
                }
            })
            .collect();
        parts.sort();
        parts.join("·")
    }
}

impl std::ops::Mul for Dimension {
    type Output = Dimension;
    fn mul(self, other: Dimension) -> Dimension {
        self.mul(&other)
    }
}

impl std::ops::Div for Dimension {
    type Output = Dimension;
    fn div(self, other: Dimension) -> Dimension {
        self.div(&other)
    }
}

#[derive(Debug, Clone)]
pub struct DimensionResult {
    pub dimension: Dimension,
    pub is_consistent: bool,
    pub errors: Vec<String>,
}

pub struct DimensionalAnalysis {
    interner: Arc<Interner>,
    var_dimensions: HashMap<SymbolId, Dimension>,
    constant_dimensions: HashMap<SymbolId, Dimension>,
}

impl DimensionalAnalysis {
    pub fn new(interner: Arc<Interner>) -> Self {
        let mut constant_dimensions = HashMap::new();
        // SI base constants
        constant_dimensions.insert(SymbolId::new(interner.intern("c")), Dimension::length() / Dimension::time()); // speed of light
        constant_dimensions.insert(SymbolId::new(interner.intern("h")), Dimension::mass() * Dimension::length().pow(2) / Dimension::time()); // Planck constant
        constant_dimensions.insert(SymbolId::new(interner.intern("hbar")), Dimension::mass() * Dimension::length().pow(2) / Dimension::time()); // reduced Planck
        constant_dimensions.insert(SymbolId::new(interner.intern("G")), Dimension::length().pow(3) / (Dimension::mass() * Dimension::time().pow(2))); // gravitational constant
        constant_dimensions.insert(SymbolId::new(interner.intern("k_B")), Dimension::mass() * Dimension::length().pow(2) / (Dimension::time().pow(2) * BaseDimension::Temperature as i32)); // Boltzmann
        constant_dimensions.insert(SymbolId::new(interner.intern("epsilon_0")), Dimension::mass().pow(-1) * Dimension::length().pow(-3) * Dimension::time().pow(4) * BaseDimension::ElectricCurrent as i32); // vacuum permittivity (simplified)
        constant_dimensions.insert(SymbolId::new(interner.intern("mu_0")), Dimension::mass() * Dimension::length() / (Dimension::time().pow(2) * BaseDimension::ElectricCurrent as i32).pow(2)); // vacuum permeability

        Self {
            interner,
            var_dimensions: HashMap::new(),
            constant_dimensions,
        }
    }

    pub fn set_variable_dimension(&mut self, var: SymbolId, dim: Dimension) {
        self.var_dimensions.insert(var, dim);
    }

    pub fn set_dimension(&mut self, name: &str, dim: Dimension) {
        let sym = SymbolId::new(self.interner.intern(name));
        self.var_dimensions.insert(sym, dim);
    }

    pub fn analyze(&self, expr_id: ExprId) -> DimensionResult {
        let mut errors = Vec::new();
        let dimension = self.analyze_expr(expr_id, &mut errors);
        DimensionResult {
            dimension,
            is_consistent: errors.is_empty(),
            errors,
        }
    }

    fn analyze_expr(&self, expr_id: ExprId, errors: &mut Vec<String>) -> Dimension {
        let expr = self.interner.get(expr_id);
        match expr {
            Expr::Symbol(sym) => {
                if let Some(dim) = self.var_dimensions.get(sym) {
                    dim.clone()
                } else if let Some(dim) = self.constant_dimensions.get(sym) {
                    dim.clone()
                } else {
                    errors.push(format!("Unknown dimension for symbol: {}", self.interner.resolve(*sym)));
                    Dimension::dimensionless()
                }
            }
            Expr::Number(_) => Dimension::dimensionless(),
            Expr::Add(lhs, rhs) | Expr::Sub(lhs, rhs) => {
                let dim_lhs = self.analyze_expr(*lhs, errors);
                let dim_rhs = self.analyze_expr(*rhs, errors);
                if dim_lhs != dim_rhs {
                    errors.push(format!("Dimension mismatch in addition: {} vs {}", dim_lhs.to_string(), dim_rhs.to_string()));
                }
                dim_lhs
            }
            Expr::Mul(lhs, rhs) => {
                self.analyze_expr(*lhs, errors) * self.analyze_expr(*rhs, errors)
            }
            Expr::Div(lhs, rhs) => {
                self.analyze_expr(*lhs, errors) / self.analyze_expr(*rhs, errors)
            }
            Expr::Pow(base, exp) => {
                let base_dim = self.analyze_expr(*base, errors);
                if let Expr::Number(n) = self.interner.get(*exp) {
                    let exp_val = n.to_i32().unwrap_or(0);
                    base_dim.pow(exp_val)
                } else {
                    errors.push("Exponent must be dimensionless integer".to_string());
                    Dimension::dimensionless()
                }
            }
            Expr::Function(name, args) => {
                let func_name = self.interner.resolve(*name);
                match func_name.as_str() {
                    "sin" | "cos" | "tan" | "asin" | "acos" | "atan" |
                    "sinh" | "cosh" | "tanh" | "exp" | "log" | "ln" | "sqrt" => {
                        if args.len() == 1 {
                            let arg_dim = self.analyze_expr(args[0], errors);
                            if !arg_dim.is_dimensionless() {
                                errors.push(format!("Function {} requires dimensionless argument", func_name));
                            }
                            Dimension::dimensionless()
                        } else {
                            errors.push(format!("Function {} expects 1 argument", func_name));
                            Dimension::dimensionless()
                        }
                    }
                    _ => {
                        errors.push(format!("Unknown function for dimensional analysis: {}", func_name));
                        Dimension::dimensionless()
                    }
                }
            }
            Expr::Derivative(expr, var) => {
                let expr_dim = self.analyze_expr(*expr, errors);
                let var_dim = self.analyze_expr(*var, errors);
                expr_dim / var_dim
            }
            Expr::Integral(expr, var, _, _) => {
                let expr_dim = self.analyze_expr(*expr, errors);
                let var_dim = self.analyze_expr(*var, errors);
                expr_dim * var_dim
            }
            _ => {
                errors.push(format!("Unsupported expression type for dimensional analysis: {:?}", expr));
                Dimension::dimensionless()
            }
        }
    }

    pub fn check_consistency(&self, expr_id: ExprId) -> bool {
        self.analyze(expr_id).is_consistent
    }

    pub fn simplify_dimensions(&self, expr_id: ExprId) -> Option<Dimension> {
        let result = self.analyze(expr_id);
        if result.is_consistent {
            Some(result.dimension)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_dimension_arithmetic() {
        let len = Dimension::length();
        let time = Dimension::time();
        let speed = len / time;
        assert_eq!(speed.power(BaseDimension::Length), 1);
        assert_eq!(speed.power(BaseDimension::Time), -1);

        let accel = speed / time;
        assert_eq!(accel.power(BaseDimension::Length), 1);
        assert_eq!(accel.power(BaseDimension::Time), -2);
    }

    #[test]
    fn test_dimensional_analysis() {
        let interner = Arc::new(Interner::new());
        let mut dim = DimensionalAnalysis::new(Arc::clone(&interner));

        let x = SymbolId::new(interner.intern("x"));
        let t = SymbolId::new(interner.intern("t"));
        dim.set_variable_dimension(x, Dimension::length());
        dim.set_variable_dimension(t, Dimension::time());

        let expr = interner.parse("x / t").unwrap();
        let result = dim.analyze(expr);
        assert!(result.is_consistent);
        assert_eq!(result.dimension.power(BaseDimension::Length), 1);
        assert_eq!(result.dimension.power(BaseDimension::Time), -1);
    }
}