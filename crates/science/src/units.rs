//! Unit systems and conversions

use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unit {
    // SI base units
    Meter,
    Kilogram,
    Second,
    Ampere,
    Kelvin,
    Mole,
    Candela,
    // SI derived units
    Newton,
    Joule,
    Watt,
    Pascal,
    Coulomb,
    Volt,
    Farad,
    Ohm,
    Siemens,
    Weber,
    Tesla,
    Henry,
    Lumen,
    Lux,
    Becquerel,
    Gray,
    Sievert,
    Katal,
    // Other common units
    Gram,
    Centimeter,
    Minute,
    Hour,
    Day,
    Liter,
    Electronvolt,
    Angstrom,
    Atmosphere,
    Bar,
    Celsius,
    Fahrenheit,
    // Dimensionless
    Radian,
    Degree,
    Percent,
    Dimensionless,
}

impl Unit {
    pub fn symbol(&self) -> &'static str {
        match self {
            Unit::Meter => "m",
            Unit::Kilogram => "kg",
            Unit::Second => "s",
            Unit::Ampere => "A",
            Unit::Kelvin => "K",
            Unit::Mole => "mol",
            Unit::Candela => "cd",
            Unit::Newton => "N",
            Unit::Joule => "J",
            Unit::Watt => "W",
            Unit::Pascal => "Pa",
            Unit::Coulomb => "C",
            Unit::Volt => "V",
            Unit::Farad => "F",
            Unit::Ohm => "Ω",
            Unit::Siemens => "S",
            Unit::Weber => "Wb",
            Unit::Tesla => "T",
            Unit::Henry => "H",
            Unit::Lumen => "lm",
            Unit::Lux => "lx",
            Unit::Becquerel => "Bq",
            Unit::Gray => "Gy",
            Unit::Sievert => "Sv",
            Unit::Katal => "kat",
            Unit::Gram => "g",
            Unit::Centimeter => "cm",
            Unit::Minute => "min",
            Unit::Hour => "h",
            Unit::Day => "d",
            Unit::Liter => "L",
            Unit::Electronvolt => "eV",
            Unit::Angstrom => "Å",
            Unit::Atmosphere => "atm",
            Unit::Bar => "bar",
            Unit::Celsius => "°C",
            Unit::Fahrenheit => "°F",
            Unit::Radian => "rad",
            Unit::Degree => "°",
            Unit::Percent => "%",
            Unit::Dimensionless => "1",
        }
    }

    pub fn dimension(&self) -> super::dimensional::Dimension {
        use super::dimensional::{BaseDimension, Dimension};
        let mut dim = Dimension::new();
        match self {
            Unit::Meter | Unit::Centimeter | Unit::Angstrom => {
                dim.set_power(BaseDimension::Length, 1);
            }
            Unit::Kilogram | Unit::Gram => {
                dim.set_power(BaseDimension::Mass, 1);
            }
            Unit::Second | Unit::Minute | Unit::Hour | Unit::Day => {
                dim.set_power(BaseDimension::Time, 1);
            }
            Unit::Ampere => {
                dim.set_power(BaseDimension::ElectricCurrent, 1);
            }
            Unit::Kelvin | Unit::Celsius | Unit::Fahrenheit => {
                dim.set_power(BaseDimension::Temperature, 1);
            }
            Unit::Mole => {
                dim.set_power(BaseDimension::AmountOfSubstance, 1);
            }
            Unit::Candela => {
                dim.set_power(BaseDimension::LuminousIntensity, 1);
            }
            Unit::Newton => {
                dim.set_power(BaseDimension::Mass, 1);
                dim.set_power(BaseDimension::Length, 1);
                dim.set_power(BaseDimension::Time, -2);
            }
            Unit::Joule | Unit::Electronvolt => {
                dim.set_power(BaseDimension::Mass, 1);
                dim.set_power(BaseDimension::Length, 2);
                dim.set_power(BaseDimension::Time, -2);
            }
            Unit::Watt => {
                dim.set_power(BaseDimension::Mass, 1);
                dim.set_power(BaseDimension::Length, 2);
                dim.set_power(BaseDimension::Time, -3);
            }
            Unit::Pascal | Unit::Bar | Unit::Atmosphere => {
                dim.set_power(BaseDimension::Mass, 1);
                dim.set_power(BaseDimension::Length, -1);
                dim.set_power(BaseDimension::Time, -2);
            }
            Unit::Coulomb => {
                dim.set_power(BaseDimension::ElectricCurrent, 1);
                dim.set_power(BaseDimension::Time, 1);
            }
            Unit::Volt => {
                dim.set_power(BaseDimension::Mass, 1);
                dim.set_power(BaseDimension::Length, 2);
                dim.set_power(BaseDimension::Time, -3);
                dim.set_power(BaseDimension::ElectricCurrent, -1);
            }
            Unit::Farad => {
                dim.set_power(BaseDimension::Mass, -1);
                dim.set_power(BaseDimension::Length, -2);
                dim.set_power(BaseDimension::Time, 4);
                dim.set_power(BaseDimension::ElectricCurrent, 2);
            }
            Unit::Ohm => {
                dim.set_power(BaseDimension::Mass, 1);
                dim.set_power(BaseDimension::Length, 2);
                dim.set_power(BaseDimension::Time, -3);
                dim.set_power(BaseDimension::ElectricCurrent, -2);
            }
            Unit::Siemens => {
                dim.set_power(BaseDimension::Mass, -1);
                dim.set_power(BaseDimension::Length, -2);
                dim.set_power(BaseDimension::Time, 3);
                dim.set_power(BaseDimension::ElectricCurrent, 2);
            }
            Unit::Weber => {
                dim.set_power(BaseDimension::Mass, 1);
                dim.set_power(BaseDimension::Length, 2);
                dim.set_power(BaseDimension::Time, -2);
                dim.set_power(BaseDimension::ElectricCurrent, -1);
            }
            Unit::Tesla => {
                dim.set_power(BaseDimension::Mass, 1);
                dim.set_power(BaseDimension::Time, -2);
                dim.set_power(BaseDimension::ElectricCurrent, -1);
            }
            Unit::Henry => {
                dim.set_power(BaseDimension::Mass, 1);
                dim.set_power(BaseDimension::Length, 2);
                dim.set_power(BaseDimension::Time, -2);
                dim.set_power(BaseDimension::ElectricCurrent, -2);
            }
            Unit::Radian | Unit::Degree | Unit::Percent | Unit::Dimensionless => {}
            _ => {}
        }
        dim
    }

    pub fn to_base_factor(&self) -> f64 {
        match self {
            Unit::Meter => 1.0,
            Unit::Kilogram => 1.0,
            Unit::Second => 1.0,
            Unit::Ampere => 1.0,
            Unit::Kelvin => 1.0,
            Unit::Mole => 1.0,
            Unit::Candela => 1.0,
            Unit::Gram => 1e-3,
            Unit::Centimeter => 1e-2,
            Unit::Minute => 60.0,
            Unit::Hour => 3600.0,
            Unit::Day => 86400.0,
            Unit::Liter => 1e-3,
            Unit::Electronvolt => 1.602176634e-19,
            Unit::Angstrom => 1e-10,
            Unit::Atmosphere => 101325.0,
            Unit::Bar => 1e5,
            Unit::Radian => 1.0,
            Unit::Degree => std::f64::consts::PI / 180.0,
            Unit::Percent => 0.01,
            Unit::Dimensionless => 1.0,
            // Derived units
            Unit::Newton => 1.0,
            Unit::Joule => 1.0,
            Unit::Watt => 1.0,
            Unit::Pascal => 1.0,
            Unit::Coulomb => 1.0,
            Unit::Volt => 1.0,
            Unit::Farad => 1.0,
            Unit::Ohm => 1.0,
            Unit::Siemens => 1.0,
            Unit::Weber => 1.0,
            Unit::Tesla => 1.0,
            Unit::Henry => 1.0,
            Unit::Lumen => 1.0,
            Unit::Lux => 1.0,
            Unit::Becquerel => 1.0,
            Unit::Gray => 1.0,
            Unit::Sievert => 1.0,
            Unit::Katal => 1.0,
            Unit::Celsius => 1.0, // Special handling needed
            Unit::Fahrenheit => 1.0, // Special handling needed
        }
    }

    pub fn is_temperature(&self) -> bool {
        matches!(self, Unit::Celsius | Unit::Fahrenheit | Unit::Kelvin)
    }
}

#[derive(Debug, Error)]
pub enum UnitError {
    #[error("Incompatible dimensions: {0} vs {1}")]
    IncompatibleDimensions(String, String),
    #[error("Unknown unit: {0}")]
    UnknownUnit(String),
    #[error("Temperature conversion requires offset")]
    TemperatureOffset,
}

pub struct UnitSystem {
    units: HashMap<String, Unit>,
    prefixes: HashMap<String, f64>,
}

impl UnitSystem {
    pub fn si() -> Self {
        let mut units = HashMap::new();
        for unit in [
            Unit::Meter, Unit::Kilogram, Unit::Second, Unit::Ampere,
            Unit::Kelvin, Unit::Mole, Unit::Candela,
            Unit::Newton, Unit::Joule, Unit::Watt, Unit::Pascal,
            Unit::Coulomb, Unit::Volt, Unit::Farad, Unit::Ohm, Unit::Siemens,
            Unit::Weber, Unit::Tesla, Unit::Henry,
            Unit::Lumen, Unit::Lux, Unit::Becquerel, Unit::Gray, Unit::Sievert, Unit::Katal,
            Unit::Gram, Unit::Centimeter, Unit::Minute, Unit::Hour, Unit::Day,
            Unit::Liter, Unit::Electronvolt, Unit::Angstrom,
            Unit::Atmosphere, Unit::Bar, Unit::Celsius, Unit::Fahrenheit,
            Unit::Radian, Unit::Degree, Unit::Percent, Unit::Dimensionless,
        ] {
            units.insert(unit.symbol().to_string(), unit);
            // Also add common aliases
            match unit {
                Unit::Meter => { units.insert("meter".to_string(), unit); units.insert("metre".to_string(), unit); }
                Unit::Kilogram => { units.insert("kg".to_string(), unit); units.insert("kilogram".to_string(), unit); }
                Unit::Second => { units.insert("sec".to_string(), unit); units.insert("s".to_string(), unit); }
                Unit::Joule => { units.insert("J".to_string(), unit); }
                Unit::Newton => { units.insert("N".to_string(), unit); }
                Unit::Watt => { units.insert("W".to_string(), unit); }
                Unit::Pascal => { units.insert("Pa".to_string(), unit); }
                Unit::Volt => { units.insert("V".to_string(), unit); }
                Unit::Ampere => { units.insert("amp".to_string(), unit); units.insert("A".to_string(), unit); }
                Unit::Coulomb => { units.insert("C".to_string(), unit); }
                Unit::Ohm => { units.insert("ohm".to_string(), unit); }
                Unit::Kelvin => { units.insert("K".to_string(), unit); }
                Unit::Celsius => { units.insert("degC".to_string(), unit); units.insert("celsius".to_string(), unit); }
                Unit::Fahrenheit => { units.insert("degF".to_string(), unit); units.insert("fahrenheit".to_string(), unit); }
                Unit::Electronvolt => { units.insert("eV".to_string(), unit); }
                Unit::Atmosphere => { units.insert("atm".to_string(), unit); }
                Unit::Bar => { units.insert("bar".to_string(), unit); }
                _ => {}
            }
        }

        let mut prefixes = HashMap::new();
        prefixes.insert("y".to_string(), 1e-24);
        prefixes.insert("z".to_string(), 1e-21);
        prefixes.insert("a".to_string(), 1e-18);
        prefixes.insert("f".to_string(), 1e-15);
        prefixes.insert("p".to_string(), 1e-12);
        prefixes.insert("n".to_string(), 1e-9);
        prefixes.insert("u".to_string(), 1e-6);
        prefixes.insert("µ".to_string(), 1e-6);
        prefixes.insert("m".to_string(), 1e-3);
        prefixes.insert("c".to_string(), 1e-2);
        prefixes.insert("d".to_string(), 1e-1);
        prefixes.insert("da".to_string(), 1e1);
        prefixes.insert("h".to_string(), 1e2);
        prefixes.insert("k".to_string(), 1e3);
        prefixes.insert("M".to_string(), 1e6);
        prefixes.insert("G".to_string(), 1e9);
        prefixes.insert("T".to_string(), 1e12);
        prefixes.insert("P".to_string(), 1e15);
        prefixes.insert("E".to_string(), 1e18);
        prefixes.insert("Z".to_string(), 1e21);
        prefixes.insert("Y".to_string(), 1e24);

        Self { units, prefixes }
    }

    pub fn natural() -> Self {
        // Natural units: c = hbar = k_B = 1
        let mut sys = Self::si();
        // In natural units, everything is expressed in eV
        sys.units.clear();
        sys.units.insert("eV".to_string(), Unit::Electronvolt);
        sys.units.insert("GeV".to_string(), Unit::Electronvolt); // Will use prefix
        sys.units.insert("MeV".to_string(), Unit::Electronvolt);
        sys.units.insert("keV".to_string(), Unit::Electronvolt);
        sys
    }

    pub fn parse_unit(&self, s: &str) -> Result<(f64, Unit), UnitError> {
        // Handle prefixes
        for (prefix, factor) in &self.prefixes {
            if s.starts_with(prefix) {
                let rest = &s[prefix.len()..];
                if let Some(unit) = self.units.get(rest) {
                    return Ok((*factor, *unit));
                }
            }
        }
        // No prefix
        if let Some(unit) = self.units.get(s) {
            return Ok((1.0, *unit));
        }
        Err(UnitError::UnknownUnit(s.to_string()))
    }

    pub fn convert(&self, value: f64, from: &str, to: &str) -> Result<f64, UnitError> {
        // Temperature symbols "C"/"F" are ambiguous in the unit table
        // (Coulomb/Farad claim them), so resolve conversions between
        // temperature units before the generic dimension check.
        let temperature_unit = |s: &str| match s.trim() {
            "K" => Some(Unit::Kelvin),
            "C" | "°C" => Some(Unit::Celsius),
            "F" | "°F" => Some(Unit::Fahrenheit),
            _ => None,
        };
        if let (Some(fu), Some(tu)) = (temperature_unit(from), temperature_unit(to)) {
            return self.convert_temperature(value, fu, tu, 1.0, 1.0);
        }

        let (from_factor, from_unit) = self.parse_unit(from)?;
        let (to_factor, to_unit) = self.parse_unit(to)?;

        // Check dimension compatibility
        if from_unit.dimension() != to_unit.dimension() {
            return Err(UnitError::IncompatibleDimensions(
                from_unit.dimension().to_string(),
                to_unit.dimension().to_string()
            ));
        }

        // Special handling for temperature
        if from_unit.is_temperature() || to_unit.is_temperature() {
            return self.convert_temperature(value, from_unit, to_unit, from_factor, to_factor);
        }

        let from_base = value * from_factor * from_unit.to_base_factor();
        let to_base = from_base / (to_factor * to_unit.to_base_factor());
        Ok(to_base)
    }

    fn convert_temperature(&self, value: f64, from: Unit, to: Unit, from_factor: f64, to_factor: f64) -> Result<f64, UnitError> {
        // Convert to Kelvin first
        let kelvin = match from {
            Unit::Kelvin => value * from_factor,
            Unit::Celsius => value * from_factor + 273.15,
            Unit::Fahrenheit => (value - 32.0) * 5.0/9.0 + 273.15,
            _ => return Err(UnitError::TemperatureOffset),
        };

        // Convert from Kelvin to target
        let result = match to {
            Unit::Kelvin => kelvin / to_factor,
            Unit::Celsius => (kelvin - 273.15) / to_factor,
            Unit::Fahrenheit => ((kelvin - 273.15) * 9.0/5.0 + 32.0) / to_factor,
            _ => return Err(UnitError::TemperatureOffset),
        };

        Ok(result)
    }

    pub fn format_quantity(&self, value: f64, unit: Unit) -> String {
        format!("{} {}", value, unit.symbol())
    }
}

impl Default for UnitSystem {
    fn default() -> Self {
        Self::si()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_si_conversion() {
        let sys = UnitSystem::si();
        assert!((sys.convert(1.0, "m", "cm").unwrap() - 100.0).abs() < 1e-10);
        assert!((sys.convert(1.0, "km", "m").unwrap() - 1000.0).abs() < 1e-10);
        assert!((sys.convert(1.0, "kg", "g").unwrap() - 1000.0).abs() < 1e-10);
        assert!((sys.convert(1.0, "J", "eV").unwrap() - 6.24150907e18).abs() < 1e10);
    }

    #[test]
    fn test_temperature_conversion() {
        let sys = UnitSystem::si();
        assert!((sys.convert(0.0, "C", "K").unwrap() - 273.15).abs() < 1e-10);
        assert!((sys.convert(100.0, "C", "F").unwrap() - 212.0).abs() < 1e-10);
        assert!((sys.convert(32.0, "F", "C").unwrap() - 0.0).abs() < 1e-10);
        assert!((sys.convert(273.15, "K", "C").unwrap() - 0.0).abs() < 1e-10);
    }

    #[test]
    fn test_dimension_check() {
        let sys = UnitSystem::si();
        assert!(sys.convert(1.0, "m", "s").is_err()); // Length vs Time
        assert!(sys.convert(1.0, "kg", "J").is_err()); // Mass vs Energy
    }
}