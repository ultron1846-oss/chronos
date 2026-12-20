// Core expression DAG with hash-consing for Chronos symbolic AI
//
// The foundation of Chronos. Provides:
// - Interned expression DAG (hash-consed for O(1) equality)
// - Symbol table for variable management
// - Pretty printing (ASCII, LaTeX, MathML)
// - Serialization (S-expressions, JSON)
// - Reasoning context for neural integration
//
// Joke: This is the "core" because everything else is just
// a fancy wrapper around expression manipulation.

#![warn(missing_docs)]

/// Core error types
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("Reasoning budget exhausted")]
    BudgetExhausted,
    #[error("Cache miss: {0}")]
    CacheMiss(String),
    #[error("Invalid expression: {0}")]
    InvalidExpression(String),
    #[error("Fable integration error: {0}")]
    FableError(String),
    #[error("Internal error: {0}")]
    Internal(String),
}

// WASM allocator (wee_alloc for smaller binary size)
#[cfg(all(target_arch = "wasm32", not(target_os = "emscripten")))]
#[global_allocator]
static ALLOC: wee_alloc::WeeAlloc = wee_alloc::WeeAlloc::INIT;

pub mod expr;
pub mod pretty;
pub mod reasoning;
pub mod serialize;
pub mod symbol;

// Re-exports
pub use expr::{Expr, ExprBuilder, ExprId, Interner, OrderedFloat, fold_expr, map_expr};
pub use pretty::{to_ascii, to_latex, to_mathml, OutputStyle, PrettyConfig, PrettyPrinter};
pub use reasoning::{ProofStep, ReasoningContext, FableReasoningEngine, FableReasoningResult, ParsedChronosCommand};
pub use serialize::{deserialize_expr, serialize_expr, ExprBundle, LimitDir, SExpr};
pub use symbol::{intern, init_symbol_table, symbol_str, SymbolId, SymbolTable};

/// Initialize the core library (call once at startup)
///
/// Sets up the global symbol table with common mathematical symbols.
/// Must be called before using the library.
pub fn init() {
    crate::symbol::init_symbol_table();
    crate::symbol::prelude::init();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init() {
        init();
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

        let latex = to_latex(&interner, expr);
        assert!(latex.contains("1"));
        assert!(latex.contains("x"));
    }
}