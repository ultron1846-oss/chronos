// Pretty printing: LaTeX, MathML, ASCII output

use crate::expr::{Expr, ExprId, OrderedFloat};
use crate::symbol::{symbol_str, SymbolId};
use std::fmt;

/// Pretty printer configuration
#[derive(Debug, Clone)]
pub struct PrettyConfig {
    pub style: OutputStyle,
    pub precision: usize,
    pub max_depth: Option<usize>,
    pub use_unicode: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputStyle {
    Latex,
    MathMl,
    Ascii,
    Debug,
}

impl Default for PrettyConfig {
    fn default() -> Self {
        Self {
            style: OutputStyle::Latex,
            precision: 6,
            max_depth: Some(100),
            use_unicode: true,
        }
    }
}

/// Pretty printer
pub struct PrettyPrinter<'a> {
    config: PrettyConfig,
    interner: &'a crate::expr::Interner,
    depth: usize,
}

impl<'a> PrettyPrinter<'a> {
    pub fn new(interner: &'a crate::expr::Interner, config: PrettyConfig) -> Self {
        Self {
            config,
            interner,
            depth: 0,
        }
    }

    pub fn print(&mut self, id: ExprId) -> String {
        self.depth = 0;
        self.print_expr(id)
    }

    fn print_expr(&mut self, id: ExprId) -> String {
        if self.config.max_depth.map_or(false, |d| self.depth >= d) {
            return "...".to_string();
        }

        let expr = self.interner.get(id);
        self.depth += 1;
        let result = match &self.config.style {
            OutputStyle::Latex => self.to_latex(expr),
            OutputStyle::MathMl => self.to_mathml(expr),
            OutputStyle::Ascii => self.to_ascii(expr),
            OutputStyle::Debug => self.to_debug(expr),
        };
        self.depth -= 1;
        result
    }

    fn to_latex(&mut self, expr: &Expr) -> String {
        match expr {
            Expr::Var(sym) => symbol_str(*sym).to_string(),
            Expr::Int(n) => n.to_string(),
            Expr::Rat(r) => {
                if r.is_integer() {
                    r.numer().to_string()
                } else {
                    format!("\\frac{{{}}}{{{}}}", r.numer(), r.denom())
                }
            }
            Expr::Float(f) => format!("{:.prec$}", f.0, prec = self.config.precision),
            Expr::Add(args) => {
                if args.is_empty() {
                    "0".to_string()
                } else {
                    args.iter()
                        .map(|a| self.print_expr(*a))
                        .collect::<Vec<_>>()
                        .join(" + ")
                }
            }
            Expr::Mul(args) => {
                if args.is_empty() {
                    "1".to_string()
                } else {
                    args.iter()
                        .map(|a| self.print_mul_arg(*a))
                        .collect::<Vec<_>>()
                        .join(" \\cdot ")
                }
            }
            Expr::Pow(base, exp) => {
                let b = self.print_expr(*base);
                let e = self.print_expr(*exp);
                format!("{}^{{{}}}", b, e)
            }
            Expr::Fun(name, args) => {
                let fname = self.fun_name_latex(*name);
                let infix_op = match fname.as_str() {
                    "=" | "==" => Some("="),
                    "!=" => Some("\\neq"),
                    "<=" => Some("\\leq"),
                    ">=" => Some("\\geq"),
                    "<" => Some("<"),
                    ">" => Some(">"),
                    _ => None,
                };
                if args.len() == 2 {
                    if let Some(op) = infix_op {
                        format!("{} {} {}", self.print_expr(args[0]), op, self.print_expr(args[1]))
                    } else {
                        format!("{}({}, {})", fname, self.print_expr(args[0]), self.print_expr(args[1]))
                    }
                } else if args.is_empty() {
                    fname
                } else {
                    let args_str = args
                        .iter()
                        .map(|a| self.print_expr(*a))
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("{}({})", fname, args_str)
                }
            }
            Expr::Neg(e) => format!("-{}", self.print_atom(*e)),
            Expr::Sub(a, b) => format!("{} - {}", self.print_expr(*a), self.print_expr(*b)),
            Expr::Div(a, b) => format!(
                "\\frac{{{}}}{{{}}}",
                self.print_expr(*a),
                self.print_expr(*b)
            ),
            Expr::Deriv(e, var) => format!(
                "\\frac{{\\partial {}}}{{\\partial {}}}",
                self.print_expr(*e),
                symbol_str(*var)
            ),
            Expr::Integral(e, var, lo, hi) => {
                let body = self.print_expr(*e);
                let var_str = symbol_str(*var);
                match (lo, hi) {
                    (Some(l), Some(h)) => format!(
                        "\\int_{{{}}}^{{{}}} {} \\, d{}",
                        self.print_expr(*l),
                        self.print_expr(*h),
                        body,
                        var_str
                    ),
                    (Some(l), None) => format!(
                        "\\int_{{{}}}^{{\\infty}} {} \\, d{}",
                        self.print_expr(*l),
                        body,
                        var_str
                    ),
                    (None, Some(h)) => format!(
                        "\\int_{{-\\infty}}^{{{}}} {} \\, d{}",
                        self.print_expr(*h),
                        body,
                        var_str
                    ),
                    (None, None) => format!("\\int {} \\, d{}", body, var_str),
                }
            }
            Expr::Limit(e, var, point, dir) => {
                let dir_str = match dir {
                    crate::expr::LimitDir::Plus => "^+",
                    crate::expr::LimitDir::Minus => "^-",
                    crate::expr::LimitDir::Both => "",
                };
                format!(
                    "\\lim_{{{} \\to {}{}}} {}",
                    symbol_str(*var),
                    self.print_expr(*point),
                    dir_str,
                    self.print_expr(*e)
                )
            }
            Expr::Matrix(rows) => {
                let mut out = String::from("\\begin{pmatrix}");
                for (i, row) in rows.iter().enumerate() {
                    if i > 0 {
                        out.push_str(" \\\\ ");
                    }
                    out.push_str(
                        &row.iter()
                            .map(|e| self.print_expr(*e))
                            .collect::<Vec<_>>()
                            .join(" & "),
                    );
                }
                out.push_str("\\end{pmatrix}");
                out
            }
            Expr::Piecewise(pairs) => {
                let mut out = String::from("\\begin{cases}");
                for (i, (cond, body)) in pairs.iter().enumerate() {
                    if i > 0 {
                        out.push_str(" \\\\ ");
                    }
                    out.push_str(&format!(
                        "{} & \\text{{if }} {}",
                        self.print_expr(*body),
                        self.print_expr(*cond)
                    ));
                }
                out.push_str("\\end{cases}");
                out
            }
        }
    }

    fn print_mul_arg(&mut self, id: ExprId) -> String {
        match self.interner.get(id) {
            Expr::Add(_) | Expr::Sub(_, _) => format!("({})", self.print_expr(id)),
            Expr::Pow(_, _) => self.print_expr(id),
            _ => self.print_expr(id),
        }
    }

    fn print_atom(&mut self, id: ExprId) -> String {
        match self.interner.get(id) {
            Expr::Add(_) | Expr::Sub(_, _) | Expr::Mul(_) => {
                format!("({})", self.print_expr(id))
            }
            _ => self.print_expr(id),
        }
    }

    fn fun_name_latex(&self, name: SymbolId) -> String {
        let s = symbol_str(name);
        match s {
            "sin" => "\\sin".to_string(),
            "cos" => "\\cos".to_string(),
            "tan" => "\\tan".to_string(),
            "asin" => "\\arcsin".to_string(),
            "acos" => "\\arccos".to_string(),
            "atan" => "\\arctan".to_string(),
            "sinh" => "\\sinh".to_string(),
            "cosh" => "\\cosh".to_string(),
            "tanh" => "\\tanh".to_string(),
            "exp" => "\\exp".to_string(),
            "log" => "\\ln".to_string(),
            "sqrt" => "\\sqrt".to_string(),
            "abs" => "\\left|".to_string(), // special handling needed
            "floor" => "\\lfloor".to_string(),
            "ceil" => "\\lceil".to_string(),
            "sum" => "\\sum".to_string(),
            "prod" => "\\prod".to_string(),
            "lim" => "\\lim".to_string(),
            _ => s.to_string(),
        }
    }

    fn to_mathml(&mut self, expr: &Expr) -> String {
        match expr {
            Expr::Var(sym) => format!("<mi>{}</mi>", symbol_str(*sym)),
            Expr::Int(n) => format!("<mn>{}</mn>", n),
            Expr::Rat(r) => format!(
                "<mfrac><mn>{}</mn><mn>{}</mn></mfrac>",
                r.numer(),
                r.denom()
            ),
            Expr::Float(f) => format!("<mn>{:.prec$}</mn>", f.0, prec = self.config.precision),
            Expr::Add(args) => {
                let children = args
                    .iter()
                    .map(|a| self.print_expr(*a))
                    .collect::<Vec<_>>()
                    .join("<mo>+</mo>");
                format!("<mrow>{}</mrow>", children)
            }
            Expr::Mul(args) => {
                let children = args
                    .iter()
                    .map(|a| self.print_expr(*a))
                    .collect::<Vec<_>>()
                    .join("<mo>&InvisibleTimes;</mo>");
                format!("<mrow>{}</mrow>", children)
            }
            Expr::Pow(base, exp) => format!(
                "<msup>{}{}</msup>",
                self.print_expr(*base),
                self.print_expr(*exp)
            ),
            Expr::Fun(name, args) => {
                let fname = format!("<mi>{}</mi>", symbol_str(*name));
                if args.is_empty() {
                    fname
                } else {
                    let args_str = args
                        .iter()
                        .map(|a| self.print_expr(*a))
                        .collect::<Vec<_>>()
                        .join("<mo>,</mo>");
                    format!(
                        "<mrow>{}<mo>&ApplyFunction;</mo><mfenced>{}</mfenced></mrow>",
                        fname, args_str
                    )
                }
            }
            Expr::Neg(e) => format!(
                "<mrow><mo>-</mo>{}</mrow>",
                self.print_expr(*e)
            ),
            Expr::Div(a, b) => format!(
                "<mfrac>{}{}</mfrac>",
                self.print_expr(*a),
                self.print_expr(*b)
            ),
            Expr::Deriv(e, var) => format!(
                "<mfrac><mrow><mo>&#x2202;</mo>{}</mrow><mrow><mo>&#x2202;</mo>{}</mrow></mfrac>",
                self.print_expr(*e),
                symbol_str(*var)
            ),
            Expr::Integral(e, var, lo, hi) => {
                let body = self.print_expr(*e);
                let var_str = format!("<mi>{}</mi>", symbol_str(*var));
                match (lo, hi) {
                    (Some(l), Some(h)) => format!(
                        "<msubsup><mo>&#x222B;</mo>{}{}</msubsup>{}<mi>d</mi>{}",
                        self.print_expr(*l),
                        self.print_expr(*h),
                        body,
                        var_str
                    ),
                    _ => format!("<mrow><mo>&#x222B;</mo>{}<mi>d</mi>{}</mrow>", body, var_str),
                }
            }
            Expr::Limit(e, var, point, dir) => {
                let dir_str = match dir {
                    crate::expr::LimitDir::Plus => "<mo>+</mo>",
                    crate::expr::LimitDir::Minus => "<mo>-</mo>",
                    crate::expr::LimitDir::Both => "",
                };
                format!(
                    "<mrow><mi>lim</mi><munder><mo>&#x2192;</mo><mrow><mi>{}</mi>{}<mo>=</mo>{}</mrow></munder>{}</mrow>",
                    symbol_str(*var),
                    dir_str,
                    self.print_expr(*point),
                    self.print_expr(*e)
                )
            }
            _ => format!("<mrow><!-- {} --></mrow>", self.to_latex(expr)),
        }
    }

    fn to_ascii(&mut self, expr: &Expr) -> String {
        match expr {
            Expr::Var(sym) => symbol_str(*sym).to_string(),
            Expr::Int(n) => n.to_string(),
            Expr::Rat(r) => {
                if r.is_integer() {
                    r.numer().to_string()
                } else {
                    format!("({}/{})", r.numer(), r.denom())
                }
            }
            Expr::Float(f) => format!("{:.prec$}", f.0, prec = self.config.precision),
            Expr::Add(args) => {
                if args.is_empty() {
                    "0".to_string()
                } else {
                    args.iter()
                        .map(|a| self.print_expr(*a))
                        .collect::<Vec<_>>()
                        .join(" + ")
                }
            }
            Expr::Mul(args) => {
                if args.is_empty() {
                    "1".to_string()
                } else {
                    args.iter()
                        .map(|a| self.print_mul_arg_ascii(*a))
                        .collect::<Vec<_>>()
                        .join(" * ")
                }
            }
            Expr::Pow(base, exp) => format!("{}^{}", self.print_expr(*base), self.print_expr(*exp)),
            Expr::Fun(name, args) => {
                let fname = symbol_str(*name);
                if args.len() == 2 && matches!(fname, "=" | "==" | "!=" | "<" | ">" | "<=" | ">=") {
                    format!("{} {} {}", self.print_expr(args[0]), fname, self.print_expr(args[1]))
                } else if args.is_empty() {
                    fname.to_string()
                } else {
                    let args_str = args
                        .iter()
                        .map(|a| self.print_expr(*a))
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("{}({})", fname, args_str)
                }
            }
            Expr::Neg(e) => format!("-{}", self.print_atom_ascii(*e)),
            Expr::Sub(a, b) => format!("{} - {}", self.print_expr(*a), self.print_expr(*b)),
            Expr::Div(a, b) => format!("({}) / ({})", self.print_expr(*a), self.print_expr(*b)),
            Expr::Deriv(e, var) => format!("d({})/d{}", self.print_expr(*e), symbol_str(*var)),
            Expr::Integral(e, var, lo, hi) => {
                let body = self.print_expr(*e);
                let var_str = symbol_str(*var);
                match (lo, hi) {
                    (Some(l), Some(h)) => format!(
                        "integral({}, {} to {}) d{}",
                        body,
                        self.print_expr(*l),
                        self.print_expr(*h),
                        var_str
                    ),
                    _ => format!("integral({}) d{}", body, var_str),
                }
            }
            Expr::Limit(e, var, point, dir) => {
                let dir_str = match dir {
                    crate::expr::LimitDir::Plus => "+",
                    crate::expr::LimitDir::Minus => "-",
                    crate::expr::LimitDir::Both => "",
                };
                format!(
                    "limit({} -> {}{}) {}",
                    symbol_str(*var),
                    self.print_expr(*point),
                    dir_str,
                    self.print_expr(*e)
                )
            }
            Expr::Matrix(rows) => {
                let mut out = String::from("[");
                for (i, row) in rows.iter().enumerate() {
                    if i > 0 {
                        out.push_str("; ");
                    }
                    out.push_str(
                        &row.iter()
                            .map(|e| self.print_expr(*e))
                            .collect::<Vec<_>>()
                            .join(", "),
                    );
                }
                out.push(']');
                out
            }
            Expr::Piecewise(pairs) => {
                let mut out = String::from("piecewise(");
                for (i, (cond, body)) in pairs.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(&format!(
                        "{} if {}",
                        self.print_expr(*body),
                        self.print_expr(*cond)
                    ));
                }
                out.push(')');
                out
            }
        }
    }

    fn print_mul_arg_ascii(&mut self, id: ExprId) -> String {
        match self.interner.get(id) {
            Expr::Add(_) | Expr::Sub(_, _) => format!("({})", self.print_expr(id)),
            _ => self.print_expr(id),
        }
    }

    fn print_atom_ascii(&mut self, id: ExprId) -> String {
        match self.interner.get(id) {
            Expr::Add(_) | Expr::Sub(_, _) | Expr::Mul(_) => {
                format!("({})", self.print_expr(id))
            }
            _ => self.print_expr(id),
        }
    }

    fn to_debug(&mut self, expr: &Expr) -> String {
        format!("{:?}", expr)
    }
}

/// Convenience functions for common output styles
pub fn to_latex(interner: &crate::expr::Interner, id: ExprId) -> String {
    let mut printer = PrettyPrinter::new(
        interner,
        PrettyConfig {
            style: OutputStyle::Latex,
            ..Default::default()
        },
    );
    printer.print(id)
}

pub fn to_mathml(interner: &crate::expr::Interner, id: ExprId) -> String {
    let mut printer = PrettyPrinter::new(
        interner,
        PrettyConfig {
            style: OutputStyle::MathMl,
            ..Default::default()
        },
    );
    printer.print(id)
}

pub fn to_ascii(interner: &crate::expr::Interner, id: ExprId) -> String {
    let mut printer = PrettyPrinter::new(
        interner,
        PrettyConfig {
            style: OutputStyle::Ascii,
            ..Default::default()
        },
    );
    printer.print(id)
}

pub fn to_debug(interner: &crate::expr::Interner, id: ExprId) -> String {
    let mut printer = PrettyPrinter::new(
        interner,
        PrettyConfig {
            style: OutputStyle::Debug,
            ..Default::default()
        },
    );
    printer.print(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::{ExprBuilder, Interner};
    use crate::symbol::intern;

    #[test]
    fn test_latex_output() {
        let mut interner = Interner::new();
        let x = intern("x");
        let one = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(1)
        };
        let var_x = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.var(x)
        };
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.add(&[one, var_x])
        };

        eprintln!("one: {:?}, var_x: {:?}, expr: {:?}", one, var_x, expr);
        eprintln!("one expr: {:?}", interner.get(one));
        eprintln!("var_x expr: {:?}", interner.get(var_x));
        eprintln!("expr expr: {:?}", interner.get(expr));

        let latex = to_latex(&interner, expr);
        eprintln!("latex output: '{}'", latex);
        assert!(latex.contains("1"), "latex should contain '1', got: {}", latex);
        assert!(latex.contains("x"), "latex should contain 'x', got: {}", latex);
    }

    #[test]
    fn test_ascii_output() {
        let mut interner = Interner::new();
        let x = intern("x");
        let two = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(2)
        };
        let var_x = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.var(x)
        };
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.mul(&[two, var_x])
        };

        let ascii = to_ascii(&interner, expr);
        assert_eq!(ascii, "2 * x");
    }

    #[test]
    fn test_pow_latex() {
        let mut interner = Interner::new();
        let x = intern("x");
        let var_x = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.var(x)
        };
        let two = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.int(2)
        };
        let expr = {
            let mut builder = ExprBuilder::new(&mut interner);
            builder.pow(var_x, two)
        };

        let latex = to_latex(&interner, expr);
        assert_eq!(latex, "x^{2}");
    }
}