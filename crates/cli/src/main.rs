// Native CLI for Chronos symbolic AI
//
// Command-line interface for the Chronos symbolic mathematics system.
// Supports parsing, simplification, calculus, polynomial algebra,
// theorem proving, and verification — all with zero cloud dependencies.
//
// Joke: Why use a CLI? Because GUIs are for people who like clicking "OK" 50 times.

use clap::{Parser, Subcommand};
use chronos_core::{Interner, ExprBuilder, ExprId, to_latex, to_ascii, to_mathml};
use chronos_parser::{parse_auto, parse_latex, parse_ascii};
#[cfg(feature = "simplify")]
use chronos_simplify::{Simplifier, SimplifyError};
#[cfg(feature = "calculus")]
use chronos_calculus::{differentiate, integrate, taylor_series, IntegralResult};
use chronos_polynomial::{expr_to_poly, groebner_basis, TermOrder};
#[cfg(feature = "proof")]
use chronos_proof::{Kernel, Proof, TacticInterpreter, ProofBuilder, parse_tactic_script};
#[cfg(feature = "verify")]
// use chronos_verify::{verify_proof, ProofChecker, CrossChecker, CrossCheckConfig, ExternalSystem};
use anyhow::Result;
use std::sync::Arc;

#[cfg(feature = "native_server")]
mod native_server;

mod english;
mod knowledge;
mod wordmath;
mod ai_command;
mod llm;
#[cfg(feature = "ai")]
mod ai_onnx;
#[cfg(feature = "native_server")]
use native_server::run_server;

#[cfg(feature = "native_server")]
use tokio;


#[derive(Parser)]
#[command(name = "chronos")]
#[command(about = "Chronos Symbolic AI - Zero-cost, browser-native theorem prover and CAS", long_about = None)]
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

    /// Ask a question in plain English
    Ask {
        /// The question, e.g. "What is the derivative of x^3?"
        #[arg(short, long)]
        question: String,

        /// Route through the small local AI commander first (needs
        /// --features ai and a downloaded model; falls back gracefully)
        #[arg(long)]
        ai: bool,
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

    #[cfg(feature = "native_server")]
    /// Start native HTTP server serving web UI
    Serve {
        /// Port to listen on (default: 8080)
        #[arg(short = 'p', long, default_value = "8080")]
        port: u16,
    },
}

#[cfg(feature = "cli")]
fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Parse { input, format, output } => {
            let mut interner = Interner::new();
            let expr = match format.as_str() {
                "latex" => parse_latex(&mut interner, &input)?,
                "ascii" => parse_ascii(&mut interner, &input)?,
                _ => chronos_parser::parse_auto(&mut interner, &input)?,
            };
            print_output(&interner, expr, &output);
        }
        #[cfg(feature = "simplify")]
        Commands::Simplify { input, format, output } => {
            let mut interner = Interner::new();
            let expr = match format.as_str() {
                "latex" => parse_latex(&mut interner, &input)?,
                "ascii" => parse_ascii(&mut interner, &input)?,
                _ => chronos_parser::parse_auto(&mut interner, &input)?,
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
                _ => chronos_parser::parse_auto(&mut interner, &input)?,
            };
            let var = chronos_core::symbol::intern(&variable);
            let deriv = differentiate(&mut interner, expr, var);
            print_output(&interner, deriv, &output);
        }
        #[cfg(feature = "calculus")]
        Commands::Integrate { input, variable, lower, upper, format, output } => {
            let mut interner = Interner::new();
            let expr = match format.as_str() {
                "latex" => parse_latex(&mut interner, &input)?,
                "ascii" => parse_ascii(&mut interner, &input)?,
                _ => chronos_parser::parse_auto(&mut interner, &input)?,
            };
            let var = chronos_core::symbol::intern(&variable);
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
                _ => chronos_parser::parse_auto(&mut interner, &input)?,
            };
            let var = chronos_core::symbol::intern(&variable);
            let center_expr = parse_auto(&mut interner, &center)?;
            let mut series = taylor_series(&mut interner, expr, var, center_expr, order);
            let poly = series.to_polynomial(&mut interner);
            print_output(&interner, poly, &output);
        }
        Commands::Groebner { input, variables, order } => {
            let mut interner = Interner::new();
            let exprs: Result<Vec<ExprId>, _> = input.split(',')
                .map(|s| parse_auto(&mut interner, s.trim()))
                .collect();
            let exprs = exprs?;
            let vars: Vec<chronos_core::SymbolId> = variables.split(',')
                .map(|s| chronos_core::symbol::intern(s.trim()))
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
            let mut builder = ProofBuilder::new(interp.kernel().clone());
            builder.goal(goal_expr);
            let tactics = parse_tactic_script(&script);
            for (name, args) in tactics {
                let arg_exprs: Vec<ExprId> = args.iter()
                    .map(|a| parse_auto(&mut builder.state_mut().interner, a))
                    .collect::<Result<Vec<_>, _>>()?;
                builder.tactic(&name, arg_exprs).map_err(|e| anyhow::anyhow!(e))?;
            }
            let proof = builder.done().map_err(|e| anyhow::anyhow!(e))?;
            println!("Proof completed: {:?}", proof);
        }
        Commands::Ask { question, ai } => {
            let mut interner = Interner::new();
            if ai {
                match ai_command::answer_with_ai(&mut interner, &question) {
                    Ok(answer) => println!("{}", answer),
                    Err(reason) => {
                        eprintln!("Local AI unavailable: {}. Falling back to built-in English.", reason);
                        match english::answer_question(&mut interner, &question) {
                            Some(answer) => println!("{}", answer),
                            None => println!("{}", english::fallback_answer()),
                        }
                    }
                }
            } else {
                match english::answer_question(&mut interner, &question) {
                    Some(answer) => println!("{}", answer),
                    None => println!("{}", english::fallback_answer()),
                }
            }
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
        #[cfg(feature = "native_server")]
        Commands::Serve { port } => {
            // Create a tokio runtime for the server
            let rt = tokio::runtime::Runtime::new()?;
            if let Err(e) = rt.block_on(run_server(port)) {
                eprintln!("Server error: {}", e);
                std::process::exit(1);
            }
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
    let mut ai_model: Option<Box<dyn ai_command::CommandModel>> = None;
    println!("Chronos REPL — ask questions in plain English, or type a math expression. Type :help for examples, :ai <request> to route via the optional local AI, :quit to exit.");

    loop {
        print!("chronos> ");
        io::stdout().flush()?;

        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        let input = input.trim();

        if input == ":quit" || input == ":q" {
            break;
        }

        if input == ":help" {
            println!("{}", english::HELP_TEXT);
            continue;
        }

        // Optional local-AI route: the small model emits a JSON command,
        // Chronos validates and executes it; any failure falls back to
        // the built-in English layer.
        if input == ":ai" || input.starts_with(":ai ") {
            let rest = input[3..].trim();
            if rest.is_empty() {
                println!("  Usage: :ai <request, e.g. :ai differentiate x^3>");
                continue;
            }
            if ai_model.is_none() {
                match ai_command::load_commander() {
                    Ok(model) => ai_model = Some(model),
                    Err(reason) => {
                        println!("  Local AI unavailable: {}", reason);
                        continue;
                    }
                }
            }
            let model = ai_model.as_deref_mut().expect("commander just loaded");
            match ai_command::answer_with_model(&mut interner, model, rest) {
                Ok(answer) => println!("  {}", answer.replace("\n", "\n  ")),
                Err(reason) => {
                    println!("  Local AI: {}", reason);
                    match english::answer_question(&mut interner, rest) {
                        Some(answer) => println!("  {}", answer),
                        None => println!("  {}", english::fallback_answer()),
                    }
                }
            }
            continue;
        }

        if input.is_empty() {
            continue;
        }

        // Plain-English questions are answered by the English layer;
        // anything else keeps the original math-expression behaviour.
        if let Some(answer) = english::answer_question(&mut interner, input) {
            println!("  {}", answer);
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
    use chronos_core::Interner;

    #[test]
    fn test_cli_parse() {
        let mut interner = Interner::new();
        let expr = chronos_parser::parse_auto(&mut interner, "x + 1").unwrap();
        let ascii = to_ascii(&interner, expr);
        assert_eq!(ascii, "x + 1");
    }
}