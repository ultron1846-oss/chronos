// ASCII math parser using pest

use crate::error::{ParseError, ParseResult};
use pest::Parser;
use pest::Parser as PestParser;
use pest::iterators::Pair;
use pest_derive::Parser;
use chronos_core::{Expr, ExprBuilder, ExprId, Interner, SymbolId};

#[derive(Parser)]
#[grammar = "ascii.pest"]
pub struct AsciiParser;

impl AsciiParser {
    /// Parse an ASCII math expression string into an ExprId
    pub fn parse_expr(interner: &mut Interner, input: &str) -> ParseResult<ExprId> {
        let pairs = Self::parse(Rule::expression, input)?;
        let mut pairs = pairs;
        let mut builder = ExprBuilder::new(interner);
        Self::parse_pair(&mut builder, pairs.next().unwrap())
    }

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
                        "*" => Ok(builder.mul(&[first, right])),
                        "/" => Ok(builder.div(first, right)),
                        "\\" => Ok(builder.div(first, right)), // Alternative division
                        _ => Err(ParseError::UnexpectedToken {
                            expected: "* or /".to_string(),
                            found: op.to_string(),
                        }),
                    };
                }
                Ok(first)
            }
            Rule::unary => {
                let mut pairs = pair.into_inner();
                let first = pairs.next().unwrap();
                if first.as_rule() == Rule::sign {
                    let negative = first.as_str().trim() == "-";
                    let inner = Self::parse_pair(builder, pairs.next().unwrap())?;
                    if !negative {
                        return Ok(inner);
                    }
                    // Fold negation into numeric literals (-3 stays Int(-3);
                    // --x cancels) rather than wrapping in Neg.
                    return Ok(match builder.interner().get(inner).clone() {
                        Expr::Int(n) => builder.bigint(-n),
                        Expr::Rat(r) => builder.rat(-r),
                        Expr::Float(f) => builder.float(-f.0),
                        Expr::Neg(e) => e,
                        _ => builder.neg(inner),
                    });
                }
                Self::parse_pair(builder, first)
            }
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
                // Pest spans can include trailing implicit whitespace.
                let text = pair.as_str().trim();
                let s = text.trim_start_matches('-');
                let n: i64 = s.parse().map_err(|_| ParseError::InvalidNumber(text.to_string()))?;
                if text.starts_with('-') {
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
                let name = name_pair.as_str();
                let sym = chronos_core::symbol::intern(name);

                let mut args = Vec::new();
                for arg_pair in inner {
                    args.push(Self::parse_pair(builder, arg_pair)?);
                }
                Ok(builder.fun(sym, &args))
            }
            Rule::group => Self::parse_pair(builder, pair.into_inner().next().unwrap()),
            Rule::derivative => {
                let mut inner = pair.into_inner();
                let first_token = inner.next().unwrap();
                if first_token.as_str() == "d(" {
                    // d(expr)/dvar
                    let expr = Self::parse_pair(builder, inner.next().unwrap())?;
                    let var_name = inner.next().unwrap().as_str();
                    let var = chronos_core::symbol::intern(var_name);
                    Ok(builder.deriv(expr, var))
                } else {
                    // diff(expr, var)
                    let expr = Self::parse_pair(builder, first_token)?;
                    let var_name = inner.next().unwrap().as_str();
                    let var = chronos_core::symbol::intern(var_name);
                    Ok(builder.deriv(expr, var))
                }
            }
            Rule::integral => {
                let mut inner = pair.into_inner();
                let expr = Self::parse_pair(builder, inner.next().unwrap())?;
                let var_name = inner.next().unwrap().as_str();
                let var = chronos_core::symbol::intern(var_name);

                let mut lower = None;
                let mut upper = None;
                if let Some(lo_pair) = inner.next() {
                    lower = Some(Self::parse_pair(builder, lo_pair)?);
                    if let Some(hi_pair) = inner.next() {
                        upper = Some(Self::parse_pair(builder, hi_pair)?);
                    }
                }

                Ok(builder.integral(expr, var, lower, upper))
            }
            Rule::limit => {
                let mut inner = pair.into_inner();
                let expr = Self::parse_pair(builder, inner.next().unwrap())?;
                let var_name = inner.next().unwrap().as_str();
                let var = chronos_core::symbol::intern(var_name);
                let point = Self::parse_pair(builder, inner.next().unwrap())?;

                let mut dir = chronos_core::expr::LimitDir::Both;
                if let Some(dir_pair) = inner.next() {
                    match dir_pair.as_str() {
                        "+" => dir = chronos_core::expr::LimitDir::Plus,
                        "-" => dir = chronos_core::expr::LimitDir::Minus,
                        _ => {}
                    }
                }

                Ok(builder.limit(expr, var, point, dir))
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

/// Parse ASCII math string into ExprId
pub fn parse_ascii(interner: &mut Interner, input: &str) -> ParseResult<ExprId> {
    AsciiParser::parse_expr(interner, input)
}

/// Parse ASCII math and return all top-level expressions
pub fn parse_ascii_multi(interner: &mut Interner, input: &str) -> ParseResult<Vec<ExprId>> {
    let mut results = Vec::new();
    for line in input.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        results.push(parse_ascii(interner, line)?);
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
        let expr = parse_ascii(&mut interner, "x + 1").unwrap();
        let ascii = chronos_core::to_ascii(&interner, expr);
        assert_eq!(ascii, "x + 1");
    }

    #[test]
    fn test_parse_function() {
        let mut interner = Interner::new();
        let expr = parse_ascii(&mut interner, "sin(x)").unwrap();
        let ascii = chronos_core::to_ascii(&interner, expr);
        assert_eq!(ascii, "sin(x)");
    }

    #[test]
    fn test_parse_power() {
        let mut interner = Interner::new();
        let expr = parse_ascii(&mut interner, "x^2").unwrap();
        let ascii = chronos_core::to_ascii(&interner, expr);
        assert_eq!(ascii, "x^2");
    }

    #[test]
    fn test_parse_derivative() {
        let mut interner = Interner::new();
        let expr = parse_ascii(&mut interner, "diff(x^2, x)").unwrap();
        let ascii = chronos_core::to_ascii(&interner, expr);
        assert!(ascii.contains("d("));
    }

    #[test]
    fn test_parse_integral() {
        let mut interner = Interner::new();
        let expr = parse_ascii(&mut interner, "integral(x, x)").unwrap();
        let ascii = chronos_core::to_ascii(&interner, expr);
        assert!(ascii.contains("integral"));
    }

    #[test]
    fn test_parse_matrix() {
        let mut interner = Interner::new();
        let expr = parse_ascii(&mut interner, "[1, 2; 3, 4]").unwrap();
        let ascii = chronos_core::to_ascii(&interner, expr);
        assert!(ascii.contains("["));
    }

    #[test]
    fn test_parse_piecewise() {
        let mut interner = Interner::new();
        let expr = parse_ascii(&mut interner, "piecewise(x if x > 0, -x if x < 0)").unwrap();
        let ascii = chronos_core::to_ascii(&interner, expr);
        assert!(ascii.contains("piecewise"));
    }
}