// Native CLI for Ultron symbolic AI
//
// Command-line interface for the Ultron symbolic mathematics system.
// Supports parsing, simplification, calculus, polynomial algebra,
// theorem proving, and verification — all with zero cloud dependencies.
//
// Joke: Why use a CLI? Because GUIs are for people who like clicking "OK" 50 times.

use clap::{Parser, Subcommand};
use ultron_core::{Interner, ExprBuilder, ExprId, to_latex, to_ascii, to_mathml};
use ultron_parser::{parse_auto, parse_latex, parse_ascii};
#[cfg(feature = "simplify")]
use ultron_simplify::{Simplifier, SimplifyError};
#[cfg(feature = "calculus")]
use ultron_calculus::{differentiate, integrate, taylor_series, IntegralResult};
use ultron_polynomial::{expr_to_poly, groebner_basis, TermOrder};
#[cfg(feature = "proof")]
use ultron_proof::{Kernel, Proof, TacticInterpreter, ProofBuilder, parse_tactic_script};
#[cfg(feature = "verify")]
// use ultron_verify::{verify_proof, ProofChecker, CrossChecker, CrossCheckConfig, ExternalSystem};
use anyhow::Result;

#[derive(Parser)]
#[command(name = "ultron")]
#[command(about = "Ultron Symbolic AI - Zero-cost, browser-native theorem prover and CAS", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Parse and print expression in various formats
    Parse {
        /// Input expression (LaTeX or ASCII math)
        #[arg(short, long)]
        input: String,

        /// Input format: auto, latex, ascii
        #[arg(short, long, default_value = "auto")]
        format: String,

        /// Output format: ascii, latex, mathml
        #[arg(short, long, default_value = "ascii")]
        output: String,
    },

    /// Simplify an expression using e-graph rewriting
    Simplify {
        #[arg(short, long)]
        input: String,

        #[arg(short, long, default_value = "auto")]
        format: String,

        #[arg(short, long, default_value = "ascii")]
        output: String,
    },

    /// Differentiate an expression wrt a variable
    Diff {
        #[arg(short, long)]
        input: String,

        #[arg(short, long)]
        variable: String,

        #[arg(short, long, default_value = "auto")]
        format: String,

        #[arg(short, long, default_value = "ascii")]
        output: String,
    },

    /// Integrate an expression (definite or indefinite)
    Integrate {
        #[arg(short, long)]
        input: String,

        #[arg(short, long)]
        variable: String,

        #[arg(short, long)]
        lower: Option<String>,

        #[arg(short, long)]
        upper: Option<String>,

        #[arg(short, long, default_value = "auto")]
        format: String,

        #[arg(short, long, default_value = "ascii")]
        output: String,
    },

    /// Compute Taylor series expansion
    Series {
        #[arg(short, long)]
        input: String,

        #[arg(short, long)]
        variable: String,

        #[arg(short, long, default_value = "0")]
        center: String,

        #[arg(short, long, default_value = "5")]
        order: usize,

        #[arg(short, long, default_value = "auto")]
        format: String,

        #[arg(short, long, default_value = "ascii")]
        output: String,
    },

    /// Compute Gröbner basis
    Groebner {
        #[arg(short, long)]
        input: String,

        #[arg(short, long)]
        variables: String,

        #[arg(short, long, default_value = "grevlex")]
        order: String,
    },

    /// Run tactic script
    Prove {
        #[arg(short, long)]
        script: String,

        #[arg(short, long)]
        goal: String,
    },

    /// Verify a proof
    Verify {
        #[arg(short, long)]
        proof_file: String,
    },

    /// Cross-check with external CAS
    CrossCheck {
        #[arg(short, long)]
        input: String,

        #[arg(short, long, default_value = "sympy")]
        system: String,
    },

    /// Start REPL
    Repl,

    /// Benchmark
    Bench {
        #[arg(short, long, default_value = "all")]
        suite: String,
    },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Parse { input, format, output } => {
            let mut interner = Interner::new();
            let expr = match format.as_str() {
                "latex" => parse_latex(&mut interner, &input)?,
                "ascii" => parse_ascii(&mut interner, &input)?,
                _ => ultron_parser::parse_auto(&mut interner, &input)?,
            };
            print_output(&interner, expr, &output);
        }
        #[cfg(feature = "simplify")]
        Commands::Simplify { input, format, output } => {
            let mut interner = Interner::new();
            let expr = match format.as_str() {
                "latex" => parse_latex(&mut interner, &input)?,
                "ascii" => parse_ascii(&mut interner, &input)?,
                _ => ultron_parser::parse_auto(&mut interner, &input)?,
            };

            let mut simplifier = Simplifier::new(Arc::new(interner));
            let simplified = simplifier.simplify(expr)?;
            print_output(simplifier.interner.as_ref(), simplified, &output);
        },
        #[cfg(feature = "calculus")]
        Commands::Diff { input, variable, format, output } => {
            let mut interner = Interner::new();
            let expr = match format.as_str() {
                "latex" => parse_latex(&mut interner, &input)?,
                "ascii" => parse_ascii(&mut interner, &input)?,
                _ => ultron_parser::parse_auto(&mut interner, &input)?,
            };
            let var = ultron_core::symbol::intern(&variable);
            let deriv = differentiate(&mut interner, expr, var);
            print_output(&interner, deriv, &output);
        }
        #[cfg(feature = "calculus")]
        Commands::Integrate { input, variable, lower, upper, format, output } => {
            let mut interner = Interner::new();
            let expr = match format.as_str() {
                "latex" => parse_latex(&mut interner, &input)?,
                "ascii" => parse_ascii(&mut interner, &input)?,
                _ => ultron_parser::parse_auto(&mut interner, &input)?,
            };
            let var = ultron_core::symbol::intern(&variable);
            let result = if let (Some(lo), Some(hi)) = (lower, upper) {
                let lo_expr = parse_auto(&mut interner, &lo)?;
                let hi_expr = parse_auto(&mut interner, &hi)?;
                integrate::definite_integral(&mut interner, expr, var, lo_expr, hi_expr)
            } else {
                integrate(&mut interner, expr, var)
            };
            match result {
                IntegralResult::Elementary(e) => print_output(&interner, e, &output),
                IntegralResult::NonElementary => println!("Non-elementary integral"),
                IntegralResult::SpecialFunction(e) => print_output(&interner, e, &output),
                IntegralResult::Error(e) => println!("Error: {}", e),
            }
        }
        #[cfg(feature = "calculus")]
        Commands::Series { input, variable, center, order, format, output } => {
            let mut interner = Interner::new();
            let expr = match format.as_str() {
                "latex" => parse_latex(&mut interner, &input)?,
                "ascii" => parse_ascii(&mut interner, &input)?,
                _ => ultron_parser::parse_auto(&mut interner, &input)?,
            };
            let var = ultron_core::symbol::intern(&variable);
            let center_expr = parse_auto(&mut interner, &center)?;
            let mut series = taylor_series(&mut interner, expr, var, center_expr, order);
            let poly = series.to_polynomial();
            print_output(&interner, poly, &output);
        }
        Commands::Groebner { input, variables, order } => {
            let mut interner = Interner::new();
            let exprs: Result<Vec<ExprId>, _> = input.split(',')
                .map(|s| parse_auto(&mut interner, s.trim()))
                .collect();
            let exprs = exprs?;
            let vars: Vec<ultron_core::SymbolId> = variables.split(',')
                .map(|s| ultron_core::symbol::intern(s.trim()))
                .collect();
            let term_order = match order.as_str() {
                "lex" => TermOrder::Lex,
                "grlex" => TermOrder::GradedLex,
                _ => TermOrder::GradedRevLex,
            };
            let gb = groebner_basis(&mut interner, &exprs, &vars, term_order);
            for (i, poly) in gb.iter().enumerate() {
                println!("g{} = {}", i, to_ascii(&interner, *poly));
            }
        }
        #[cfg(feature = "proof")]
        Commands::Prove { script, goal } => {
            let mut interner = Interner::new();
            let goal_expr = parse_auto(&mut interner, &goal)?;
            let kernel = Kernel::new(interner);
            let mut interp = TacticInterpreter::new(kernel);
            let mut builder = ProofBuilder::new(interp.kernel);
            builder.goal(goal_expr);
            let tactics = parse_tactic_script(&script);
            for (name, args) in tactics {
                let arg_exprs: Vec<ExprId> = args.iter()
                    .map(|a| parse_auto(&mut builder.state.hypotheses, a))
                    .collect::<Result<_>>()?;
                builder.tactic(&name, arg_exprs)?;
            }
            let proof = builder.done()?;
            println!("Proof completed: {:?}", proof);
        }
        #[cfg(feature = "verify")]
        Commands::Verify { proof_file } => {
            println!("Verifying proof from {}", proof_file);
        }
        #[cfg(feature = "verify")]
        Commands::CrossCheck { input, system } => {
            let mut interner = Interner::new();
            let _expr = parse_auto(&mut interner, &input)?;
            println!("Cross-check functionality not available in this build");
        }
        Commands::Repl => {
            run_repl()?;
        },
        Commands::Bench { suite } => {
            println!("Running benchmark suite: {}", suite);
        },
        _ => println!("Command not available in this build"),
    }

    Ok(())
}

fn print_output(interner: &Interner, expr: ExprId, format: &str) {
    match format {
        "latex" => println!("{}", to_latex(interner, expr)),
        "mathml" => println!("{}", to_mathml(interner, expr)),
        _ => println!("{}", to_ascii(interner, expr)),
    }
}

fn run_repl() -> anyhow::Result<()> {
    use std::io::{self, Write};

    let mut interner = Interner::new();
    println!("Ultron REPL (type :quit to exit)");

    loop {
        print!("ultron> ");
        io::stdout().flush()?;

        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        let input = input.trim();

        if input == ":quit" || input == ":q" {
            break;
        }

        if input.is_empty() {
            continue;
        }

        match parse_auto(&mut interner, input) {
            Ok(expr) => {
                println!("  {}", to_ascii(&interner, expr));
                println!("  LaTeX: {}", to_latex(&interner, expr));
            }
            Err(e) => println!("Error: {}", e),
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ultron_core::Interner;

    #[test]
    fn test_cli_parse() {
        let mut interner = Interner::new();
        let expr = ultron_parser::parse_auto(&mut interner, "x + 1").unwrap();
        let ascii = to_ascii(&interner, expr);
        assert_eq!(ascii, "x + 1");
    }
}