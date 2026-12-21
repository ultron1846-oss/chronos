//! Chemistry: stoichiometry, reaction balancing, equilibrium

use chronos_core::{Expr, ExprId, Interner, SymbolId, ExprBuilder};
use std::sync::{Arc, RwLock};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ChemistryError {
    #[error("Unbalanced equation")]
    Unbalanced,
    #[error("Invalid species: {0}")]
    InvalidSpecies(String),
    #[error("Singular matrix")]
    SingularMatrix,
    #[error("Internal error: {0}")]
    Internal(String),
}

#[derive(Debug, Clone)]
pub struct Species {
    pub formula: String,
    pub composition: HashMap<String, i32>, // element -> count
    pub charge: i32,
    pub phase: Phase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Solid,
    Liquid,
    Gas,
    Aqueous,
}

impl Species {
    pub fn parse(formula: &str) -> Result<Self, ChemistryError> {
        let (composition, charge) = parse_formula(formula)?;
        Ok(Species {
            formula: formula.to_string(),
            composition,
            charge,
            phase: Phase::Aqueous,
        })
    }

    pub fn elements(&self) -> Vec<String> {
        self.composition.keys().cloned().collect()
    }
}

/// Parse a charge spec at `chars[*i..]`: optional sign and magnitude
/// digits in any order (`+`, `-`, `2-`, `2+`, `+2`). Consumes the
/// spec; magnitude defaults to 1 when no digits are present.
fn parse_charge(chars: &[char], i: &mut usize) -> i32 {
    let mut sign = 1;
    let mut num = 0;
    let mut seen_digit = false;
    while *i < chars.len() {
        match chars[*i] {
            '+' => sign = 1,
            '-' => sign = -1,
            c if c.is_ascii_digit() => {
                num = num * 10 + (c as u8 - b'0') as i32;
                seen_digit = true;
            }
            _ => break,
        }
        *i += 1;
    }
    sign * if seen_digit { num } else { 1 }
}

fn parse_formula(formula: &str) -> Result<(HashMap<String, i32>, i32), ChemistryError> {
    let mut composition = HashMap::new();
    let mut charge = 0;
    let mut i = 0;
    let chars: Vec<char> = formula.chars().collect();

    while i < chars.len() {
        if chars[i] == '^' || chars[i] == '_' {
            // Charge notation: ^+, ^-, ^2-, ^2+, or name form _2-
            i += 1;
            charge = parse_charge(&chars, &mut i);
            continue;
        }
        if chars[i] == '+' || chars[i] == '-' {
            // Bare charge suffix: H+, OH-, HCO3-
            charge = parse_charge(&chars, &mut i);
            continue;
        }

        // Parse element symbol
        if !chars[i].is_ascii_uppercase() {
            return Err(ChemistryError::InvalidSpecies(formula.to_string()));
        }
        let mut elem = String::new();
        elem.push(chars[i]);
        i += 1;
        while i < chars.len() && chars[i].is_ascii_lowercase() {
            elem.push(chars[i]);
            i += 1;
        }

        // Parse count
        let mut count = 0;
        while i < chars.len() && chars[i].is_ascii_digit() {
            count = count * 10 + (chars[i] as u8 - b'0') as i32;
            i += 1;
        }
        if count == 0 { count = 1; }

        *composition.entry(elem).or_insert(0) += count;
    }

    Ok((composition, charge))
}

#[derive(Debug, Clone)]
pub struct Reaction {
    pub reactants: Vec<(i32, Species)>, // (coefficient, species)
    pub products: Vec<(i32, Species)>,
}

impl Reaction {
    pub fn new(reactants: Vec<(i32, Species)>, products: Vec<(i32, Species)>) -> Self {
        Self { reactants, products }
    }

    pub fn from_strings(reactants: &[&str], products: &[&str]) -> Result<Self, ChemistryError> {
        let reactants: Result<Vec<_>, _> = reactants.iter()
            .map(|s| parse_stoich(s))
            .collect();
        let products: Result<Vec<_>, _> = products.iter()
            .map(|s| parse_stoich(s))
            .collect();

        Ok(Self {
            reactants: reactants?,
            products: products?,
        })
    }

    pub fn all_species(&self) -> Vec<&Species> {
        self.reactants.iter().map(|(_, s)| s).chain(self.products.iter().map(|(_, s)| s)).collect()
    }

    pub fn all_elements(&self) -> Vec<String> {
        let mut elements = std::collections::HashSet::new();
        for (_, s) in &self.reactants {
            for e in s.elements() { elements.insert(e); }
        }
        for (_, s) in &self.products {
            for e in s.elements() { elements.insert(e); }
        }
        elements.into_iter().collect()
    }
}

fn parse_stoich(s: &str) -> Result<(i32, Species), ChemistryError> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() == 1 {
        Ok((1, Species::parse(parts[0])?))
    } else if parts.len() == 2 {
        let coeff = parts[0].parse::<i32>().map_err(|_| ChemistryError::InvalidSpecies(s.to_string()))?;
        Ok((coeff, Species::parse(parts[1])?))
    } else {
        Err(ChemistryError::InvalidSpecies(s.to_string()))
    }
}

#[derive(Debug, Clone)]
pub struct BalancedEquation {
    pub reactants: Vec<(i32, Species)>,
    pub products: Vec<(i32, Species)>,
    pub coefficients: Vec<i32>,
}

pub struct ChemistryDatabase {
    interner: Arc<RwLock<Interner>>,
    species_db: HashMap<String, Species>,
    reactions: HashMap<String, Reaction>,
    equilibrium_data: HashMap<String, EquilibriumData>,
}

struct EquilibriumData {
    log_k: f64,
    delta_h: f64, // J/mol
    temperature: f64, // K
}

impl ChemistryDatabase {
    pub fn new(interner: Arc<RwLock<Interner>>) -> Self {
        let mut db = Self {
            interner,
            species_db: HashMap::new(),
            reactions: HashMap::new(),
            equilibrium_data: HashMap::new(),
        };
        db.init_common_species();
        db.init_common_reactions();
        db
    }

    fn init_common_species(&mut self) {
        let species = [
            ("H2O", "H2O"),
            ("H+", "H^+"),
            ("OH-", "OH^-"),
            ("Na+", "Na^+"),
            ("Cl-", "Cl^-"),
            ("CO2", "CO2"),
            ("H2CO3", "H2CO3"),
            ("HCO3-", "HCO3^-"),
            ("CO3_2-", "CO3^2-"),
            ("NH3", "NH3"),
            ("NH4+", "NH4^+"),
            ("O2", "O2"),
            ("H2", "H2"),
            ("CO", "CO"),
            ("CH4", "CH4"),
            ("C", "C"),
        ];
        for (name, formula) in species {
            if let Ok(s) = Species::parse(formula) {
                self.species_db.insert(name.to_string(), s);
            }
        }
    }

    fn init_common_reactions(&mut self) {
        // Water autoionization
        self.reactions.insert("water_autoionization".to_string(),
            Reaction::from_strings(&["H2O"], &["H+", "OH-"]).unwrap());
        // Combustion
        self.reactions.insert("methane_combustion".to_string(),
            Reaction::from_strings(&["CH4", "2 O2"], &["CO2", "2 H2O"]).unwrap());
        self.reactions.insert("hydrogen_combustion".to_string(),
            Reaction::from_strings(&["2 H2", "O2"], &["2 H2O"]).unwrap());
        // Acid-base
        self.reactions.insert("carbonic_acid".to_string(),
            Reaction::from_strings(&["CO2", "H2O"], &["H2CO3"]).unwrap());
        self.reactions.insert("bicarbonate".to_string(),
            Reaction::from_strings(&["H2CO3"], &["H+", "HCO3-"]).unwrap());
        self.reactions.insert("carbonate".to_string(),
            Reaction::from_strings(&["HCO3-"], &["H+", "CO3_2-"]).unwrap());
        // Ammonia
        self.reactions.insert("ammonia_protonation".to_string(),
            Reaction::from_strings(&["NH3", "H+"], &["NH4+"]).unwrap());

        // Equilibrium constants at 298K
        self.equilibrium_data.insert("water_autoionization".to_string(), EquilibriumData { log_k: -14.0, delta_h: 55800.0, temperature: 298.15 });
        self.equilibrium_data.insert("carbonic_acid".to_string(), EquilibriumData { log_k: -6.35, delta_h: 20000.0, temperature: 298.15 });
        self.equilibrium_data.insert("bicarbonate".to_string(), EquilibriumData { log_k: -10.33, delta_h: 15000.0, temperature: 298.15 });
        self.equilibrium_data.insert("ammonia_protonation".to_string(), EquilibriumData { log_k: 9.25, delta_h: -52000.0, temperature: 298.15 });
    }

    /// Balance a chemical equation using linear algebra
    pub fn balance(&self, reactants: &[&str], products: &[&str]) -> Result<BalancedEquation, ChemistryError> {
        let reaction = Reaction::from_strings(reactants, products)?;
        let elements = reaction.all_elements();
        let species_list = reaction.all_species();

        if elements.is_empty() || species_list.is_empty() {
            return Err(ChemistryError::Unbalanced);
        }

        // Build composition matrix: rows = elements, cols = species
        let mut matrix = vec![vec![0i32; species_list.len()]; elements.len()];
        for (j, species) in species_list.iter().enumerate() {
            for (i, elem) in elements.iter().enumerate() {
                matrix[i][j] = *species.composition.get(elem).unwrap_or(&0);
            }
        }

        // Reactants are positive, products are negative
        for (j, (coeff, _)) in reaction.reactants.iter().enumerate() {
            for i in 0..elements.len() {
                matrix[i][j] *= *coeff;
            }
        }
        for (j, (coeff, _)) in reaction.products.iter().enumerate() {
            let idx = reaction.reactants.len() + j;
            for i in 0..elements.len() {
                matrix[i][idx] *= -(*coeff as i32);
            }
        }

        // Find nullspace (simplified - use rational arithmetic)
        let coeffs = find_nullspace_integer(&matrix)?;
        if coeffs.is_empty() {
            return Err(ChemistryError::Unbalanced);
        }

        // Normalize to smallest integers
        let gcd_all = coeffs.iter().fold(coeffs[0], |acc, &x| gcd(acc, x));
        let coeffs: Vec<i32> = coeffs.iter().map(|&x| x / gcd_all).collect();

        // Ensure positive coefficients
        let min_coeff = *coeffs.iter().min().unwrap();
        let coeffs: Vec<i32> = if min_coeff < 0 {
            coeffs.iter().map(|&x| -x).collect()
        } else {
            coeffs
        };

        let mut balanced = BalancedEquation {
            reactants: Vec::new(),
            products: Vec::new(),
            coefficients: coeffs.clone(),
        };

        for (i, (coeff, species)) in reaction.reactants.iter().enumerate() {
            balanced.reactants.push((coeffs[i] * coeff, species.clone()));
        }
        for (i, (coeff, species)) in reaction.products.iter().enumerate() {
            let idx = reaction.reactants.len() + i;
            balanced.products.push((coeffs[idx] * coeff, species.clone()));
        }

        Ok(balanced)
    }

    pub fn equilibrium_constant(&self, reaction_name: &str, temperature: f64) -> Result<f64, ChemistryError> {
        let data = self.equilibrium_data.get(reaction_name)
            .ok_or_else(|| ChemistryError::Internal(format!("Unknown reaction: {}", reaction_name)))?;

        // Van't Hoff equation: ln(K2/K1) = -ΔH/R * (1/T2 - 1/T1)
        const R: f64 = 8.314462618;
        let ln_k1 = data.log_k * std::f64::consts::LN_10;
        let ln_k2 = ln_k1 - data.delta_h / R * (1.0/temperature - 1.0/data.temperature);
        Ok(10f64.powf(ln_k2 / std::f64::consts::LN_10))
    }

    pub fn ph_of_weak_acid(&self, ka: f64, concentration: f64) -> f64 {
        // [H+] = sqrt(Ka * C) for weak acid
        let h = (ka * concentration).sqrt();
        -h.log10()
    }

    pub fn buffer_ph(&self, ka: f64, acid_conc: f64, base_conc: f64) -> f64 {
        // Henderson-Hasselbalch: pH = pKa + log([A-]/[HA])
        let pka = -ka.log10();
        pka + (base_conc / acid_conc).log10()
    }
}

fn find_nullspace_integer(matrix: &[Vec<i32>]) -> Result<Vec<i32>, ChemistryError> {
    // Simplified integer nullspace finding using Gaussian elimination over rationals
    // For a proper implementation, use Smith normal form or similar
    let rows = matrix.len();
    if rows == 0 { return Ok(vec![]); }
    let cols = matrix[0].len();

    // Convert to f64 for simplicity (in production, use exact rational arithmetic)
    let mut mat: Vec<Vec<f64>> = matrix.iter()
        .map(|row| row.iter().map(|&x| x as f64).collect())
        .collect();

    // Gaussian elimination to RREF
    let mut row = 0;
    let mut pivot_cols = Vec::new();

    for col in 0..cols {
        // Find pivot
        let mut pivot_row = None;
        for r in row..rows {
            if mat[r][col].abs() > 1e-10 {
                pivot_row = Some(r);
                break;
            }
        }
        if let Some(p) = pivot_row {
            if p != row {
                mat.swap(row, p);
            }
            // Normalize pivot row
            let pivot = mat[row][col];
            for c in col..cols {
                mat[row][c] /= pivot;
            }
            // Eliminate other rows
            for r in 0..rows {
                if r != row {
                    let factor = mat[r][col];
                    for c in col..cols {
                        mat[r][c] -= factor * mat[row][c];
                    }
                }
            }
            pivot_cols.push(col);
            row += 1;
            if row >= rows { break; }
        }
    }

    // Find free variables
    let mut is_pivot = vec![false; cols];
    for &c in &pivot_cols { is_pivot[c] = true; }

    let free_vars: Vec<usize> = (0..cols).filter(|&c| !is_pivot[c]).collect();
    if free_vars.is_empty() {
        return Ok(vec![]);
    }

    // Set first free variable to 1, others to 0
    let mut solution = vec![0.0; cols];
    solution[free_vars[0]] = 1.0;

    // Back-substitute
    for (r, &pc) in pivot_cols.iter().enumerate().rev() {
        let mut sum = 0.0;
        for c in (pc+1)..cols {
            sum += mat[r][c] * solution[c];
        }
        solution[pc] = -sum;
    }

    // Convert to integers (multiply by LCM of denominators)
    let mut denom = 1;
    for &v in &solution {
        if v != 0.0 {
            let frac = v.fract().abs();
            if frac > 1e-10 {
                // Approximate denominator
                let d = (1.0 / frac).round() as i64;
                denom = lcm(denom, d);
            }
        }
    }

    let int_solution: Vec<i32> = solution.iter()
        .map(|&v| (v * denom as f64).round() as i32)
        .collect();

    Ok(int_solution)
}

fn gcd(a: i32, b: i32) -> i32 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

fn lcm(a: i64, b: i64) -> i64 {
    if a == 0 || b == 0 { return 0; }
    (a / gcd(a as i32, b as i32) as i64) * b
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_species_parse() {
        let h2o = Species::parse("H2O").unwrap();
        assert_eq!(h2o.composition.get("H"), Some(&2));
        assert_eq!(h2o.composition.get("O"), Some(&1));
        assert_eq!(h2o.charge, 0);

        let ion = Species::parse("H^+").unwrap();
        assert_eq!(ion.charge, 1);
        assert_eq!(ion.composition.get("H"), Some(&1));
    }

    #[test]
    fn test_balance_simple() {
        let interner = Arc::new(RwLock::new(Interner::new()));
        let db = ChemistryDatabase::new(Arc::clone(&interner));

        // H2 + O2 -> H2O
        let balanced = db.balance(&["H2", "O2"], &["H2O"]).unwrap();
        assert_eq!(balanced.coefficients.len(), 3);
        // Should be 2 H2 + 1 O2 -> 2 H2O
        assert!(balanced.coefficients.iter().any(|&c| c == 2));
    }

    #[test]
    fn test_balance_combustion() {
        let interner = Arc::new(RwLock::new(Interner::new()));
        let db = ChemistryDatabase::new(Arc::clone(&interner));

        // CH4 + O2 -> CO2 + H2O
        let balanced = db.balance(&["CH4", "O2"], &["CO2", "H2O"]).unwrap();
        // CH4 + 2O2 -> CO2 + 2H2O
        assert_eq!(balanced.coefficients.len(), 4);
    }

    #[test]
    fn test_equilibrium_constant() {
        let interner = Arc::new(RwLock::new(Interner::new()));
        let db = ChemistryDatabase::new(Arc::clone(&interner));

        let kw = db.equilibrium_constant("water_autoionization", 298.15).unwrap();
        assert!((kw - 1e-14).abs() < 1e-15);
    }
}