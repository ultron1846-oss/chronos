// Parser for LaTeX and ASCII math
//
// Supports two input formats:
// - LaTeX: standard math notation (\frac{1}{2}, \int_0^1, etc.)
// - ASCII: programmer-friendly (x^2 + 1, sin(x), etc.)
// Auto-detection picks based on backslashes and common LaTeX commands.
//
// Joke: The parser has two modes: "I speak LaTeX" and "I speak human".
// It's bilingual, but only in math.

pub mod ascii;
pub mod error;
pub mod latex;

pub use ascii::{parse_ascii, parse_ascii_multi};
pub use error::{ParseError, ParseResult, Span};
pub use latex::{parse_latex, parse_latex_multi};

use chronos_core::{ExprId, Interner};

/// Parse with automatic format detection
///
/// Heuristic: if input contains backslashes or LaTeX commands,
/// treat as LaTeX; otherwise treat as ASCII math.
pub fn parse_auto(interner: &mut Interner, input: &str) -> ParseResult<ExprId> {
    let trimmed = input.trim();
    if trimmed.contains('\\') || trimmed.starts_with('{') || trimmed.contains("frac") || trimmed.contains("int") {
        parse_latex(interner, trimmed)
    } else {
        parse_ascii(interner, trimmed)
    }
}

/// Parse multiple expressions with auto-detection
///
/// Splits by lines, skips empty lines and comments (% or #),
/// parses each line with auto-detection.
pub fn parse_auto_multi(interner: &mut Interner, input: &str) -> ParseResult<Vec<ExprId>> {
    let mut results = Vec::new();
    for line in input.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('%') || line.starts_with('#') {
            continue;
        }
        results.push(parse_auto(interner, line)?);
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_auto_latex() {
        let mut interner = Interner::new();
        let expr = parse_auto(&mut interner, "x^2 + 1").unwrap();
        let ascii = chronos_core::to_ascii(&interner, expr);
        assert_eq!(ascii, "x^2 + 1");
    }

    #[test]
    fn test_auto_ascii() {
        let mut interner = Interner::new();
        let expr = parse_auto(&mut interner, "x + 1").unwrap();
        let ascii = chronos_core::to_ascii(&interner, expr);
        assert_eq!(ascii, "x + 1");
    }

    #[test]
    fn test_auto_fraction() {
        let mut interner = Interner::new();
        let expr = parse_auto(&mut interner, "\\frac{1}{2}").unwrap();
        let ascii = chronos_core::to_ascii(&interner, expr);
        assert_eq!(ascii, "(1) / (2)");
    }
}