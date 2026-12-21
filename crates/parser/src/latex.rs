// LaTeX parser using pest

use crate::error::{ParseError, ParseResult};
use pest::Parser;
use pest::iterators::Pair;
use pest_derive::Parser;
use chronos_core::{ExprBuilder, ExprId, Interner, SymbolId};

#[derive(Parser)]
#[grammar = "latex.pest"]
pub struct LatexParser;

impl LatexParser {
    /// Parse a LaTeX expression string into an ExprId
    pub fn parse_expr(interner: &mut Interner, input: &str) -> ParseResult<ExprId> {
        let pairs = Self::parse(Rule::expression, input)?;
        let mut builder = ExprBuilder::new(interner);
        let mut pairs = pairs;
        Self::parse_pair(&mut builder, pairs.next().unwrap())
    }

    /// Parse a LaTeX string into a pair iterator
    fn parse_pair(builder: &mut ExprBuilder, pair: Pair<Rule>) -> ParseResult<ExprId> {
        match pair.as_rule() {
            Rule::expression => {
                let mut pairs = pair.into_inner();
                let first = Self::parse_pair(builder, pairs.next().unwrap())?;
                while let Some(pair) = pairs.next() {
                    let op = pair.as_str();
                    let right = Self::parse_pair(builder, pairs.next().unwrap())?;
                    return match op {
                        "+" => Ok(builder.add(&[first, right])),
                        "-" => Ok(builder.sub(first, right)),
                        _ => Err(ParseError::UnexpectedToken {
                            expected: "+ or -".to_string(),
                            found: op.to_string(),
                        }),
                    };
                }
                Ok(first)
            }
            Rule::term => {
                let mut pairs = pair.into_inner();
                let first = Self::parse_pair(builder, pairs.next().unwrap())?;
                while let Some(pair) = pairs.next() {
                    let op = pair.as_str();
                    let right = Self::parse_pair(builder, pairs.next().unwrap())?;
                    return match op {
                        "*" | "\\cdot" | "\\times" => Ok(builder.mul(&[first, right])),
                        "/" => Ok(builder.div(first, right)),
                        _ => Err(ParseError::UnexpectedToken {
                            expected: "* or /".to_string(),
                            found: op.to_string(),
                        }),
                    };
                }
                Ok(first)
            }
            Rule::factor => Self::parse_pair(builder, pair.into_inner().next().unwrap()),
            Rule::power => {
                let mut pairs = pair.into_inner();
                let base = Self::parse_pair(builder, pairs.next().unwrap())?;
                if let Some(op_pair) = pairs.next() {
                    let _op = op_pair.as_str(); // "^" or "**"
                    let exp = Self::parse_pair(builder, pairs.next().unwrap())?;
                    Ok(builder.pow(base, exp))
                } else {
                    Ok(base)
                }
            }
            Rule::atom => Self::parse_pair(builder, pair.into_inner().next().unwrap()),
            Rule::number => Self::parse_pair(builder, pair.into_inner().next().unwrap()),
            Rule::integer => {
                let s = pair.as_str().trim().trim_start_matches('-');
                let n: i64 = s.parse().map_err(|_| ParseError::InvalidNumber(pair.as_str().to_string()))?;
                if pair.as_str().starts_with('-') {
                    Ok(builder.int(-n))
                } else {
                    Ok(builder.int(n))
                }
            }
            Rule::float => {
                let f: f64 = pair.as_str().trim().parse().map_err(|_| ParseError::InvalidNumber(pair.as_str().to_string()))?;
                Ok(builder.float(f))
            }
            Rule::variable => {
                let name = pair.as_str();
                let sym = chronos_core::symbol::intern(name);
                Ok(builder.var(sym))
            }
            Rule::function => {
                let mut inner = pair.into_inner();
                let name_pair = inner.next().unwrap();
                let name = name_pair.as_str().trim_start_matches('\\');
                let sym = chronos_core::symbol::intern(name);

                let mut args = Vec::new();
                for arg_pair in inner {
                    args.push(Self::parse_pair(builder, arg_pair)?);
                }
                Ok(builder.fun(sym, &args))
            }
            Rule::group => Self::parse_pair(builder, pair.into_inner().next().unwrap()),
            Rule::derivative => {
                // Handle \frac{\partial expr}{\partial var} or d(expr)/dvar
                let mut inner = pair.into_inner();
                let expr_pair = inner.next().unwrap();
                let var_pair = inner.next().unwrap();
                let expr = Self::parse_pair(builder, expr_pair)?;
                let var_name = var_pair.as_str();
                let var = chronos_core::symbol::intern(var_name);
                Ok(builder.deriv(expr, var))
            }
            Rule::fraction => {
                let mut inner = pair.into_inner();
                let num = Self::parse_pair(builder, inner.next().unwrap())?;
                let den = Self::parse_pair(builder, inner.next().unwrap())?;
                Ok(builder.div(num, den))
            }
            Rule::integral => {
                // Inner pairs arrive in grammar order: [lower?, upper?, body]
                // expressions followed by the variable.
                let mut exprs = Vec::new();
                let mut var = None;
                for p in pair.into_inner() {
                    match p.as_rule() {
                        Rule::expression => exprs.push(Self::parse_pair(builder, p)?),
                        Rule::variable => {
                            var = Some(chronos_core::symbol::intern(p.as_str().trim()));
                        }
                        _ => {}
                    }
                }
                let (lower, upper, body) = match exprs.len() {
                    1 => (None, None, exprs[0]),
                    3 => (Some(exprs[0]), Some(exprs[1]), exprs[2]),
                    n => {
                        return Err(ParseError::UnexpectedToken {
                            expected: "integral body with 0 or 2 bounds".to_string(),
                            found: format!("{} expressions", n),
                        });
                    }
                };

                Ok(builder.integral(
                    body,
                    var.unwrap(),
                    lower,
                    upper,
                ))
            }
            Rule::limit => {
                let mut inner = pair.into_inner();
                let var_pair = inner.next().unwrap();
                let point_pair = inner.next().unwrap();
                let expr_pair = inner.next().unwrap();

                let var_name = var_pair.as_str();
                let var = chronos_core::symbol::intern(var_name);
                let point = Self::parse_pair(builder, point_pair)?;
                let expr = Self::parse_pair(builder, expr_pair)?;

                Ok(builder.limit(expr, var, point, chronos_core::expr::LimitDir::Both))
            }
            Rule::matrix => {
                let mut rows = Vec::new();
                for row_pair in pair.into_inner() {
                    let mut row = Vec::new();
                    for elem_pair in row_pair.into_inner() {
                        row.push(Self::parse_pair(builder, elem_pair)?);
                    }
                    rows.push(row);
                }
                // Note: Matrix not fully supported in builder yet
                // Fallback to direct interner
                let matrix_expr = chronos_core::expr::Expr::Matrix(rows);
                Ok(builder.intern(matrix_expr))
            }
            Rule::piecewise => {
                let mut pairs = Vec::new();
                for piece_pair in pair.into_inner() {
                    let mut inner = piece_pair.into_inner();
                    let body = Self::parse_pair(builder, inner.next().unwrap())?;
                    let cond = Self::parse_pair(builder, inner.next().unwrap())?;
                    pairs.push((cond, body));
                }
                let piecewise_expr = chronos_core::expr::Expr::Piecewise(pairs.into());
                Ok(builder.intern(piecewise_expr))
            }
            _ => Err(ParseError::UnexpectedToken {
                expected: "expression".to_string(),
                found: format!("{:?}", pair.as_rule()),
            }),
        }
    }
}

/// Parse LaTeX string into ExprId
pub fn parse_latex(interner: &mut Interner, input: &str) -> ParseResult<ExprId> {
    LatexParser::parse_expr(interner, input)
}

/// Parse LaTeX and return all top-level expressions (for multiple expressions separated by newlines)
pub fn parse_latex_multi(interner: &mut Interner, input: &str) -> ParseResult<Vec<ExprId>> {
    let mut results = Vec::new();
    for line in input.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('%') {
            continue;
        }
        results.push(parse_latex(interner, line)?);
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_parse_simple() {
        let mut interner = Interner::new();
        let expr = parse_latex(&mut interner, "x + 1").unwrap();
        let ascii = chronos_core::to_ascii(&interner, expr);
        assert_eq!(ascii, "x + 1");
    }

    #[test]
    fn test_parse_function() {
        let mut interner = Interner::new();
        let expr = parse_latex(&mut interner, "sin(x)").unwrap();
        let ascii = chronos_core::to_ascii(&interner, expr);
        assert_eq!(ascii, "sin(x)");
    }

    #[test]
    fn test_parse_power() {
        let mut interner = Interner::new();
        let expr = parse_latex(&mut interner, "x^2").unwrap();
        let ascii = chronos_core::to_ascii(&interner, expr);
        assert_eq!(ascii, "x^2");
    }

    #[test]
    fn test_parse_fraction() {
        let mut interner = Interner::new();
        let expr = parse_latex(&mut interner, "\\frac{1}{2}").unwrap();
        let ascii = chronos_core::to_ascii(&interner, expr);
        assert_eq!(ascii, "(1) / (2)");
    }

    #[test]
    fn test_parse_derivative() {
        let mut interner = Interner::new();
        let expr = parse_latex(&mut interner, "\\frac{\\partial x^2}{\\partial x}").unwrap();
        let ascii = chronos_core::to_ascii(&interner, expr);
        assert!(ascii.contains("d("));
    }

    #[test]
    fn test_parse_integral() {
        let mut interner = Interner::new();
        let expr = parse_latex(&mut interner, "\\int x dx").unwrap();
        let ascii = chronos_core::to_ascii(&interner, expr);
        assert!(ascii.contains("integral"));
    }
}