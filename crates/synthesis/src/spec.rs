//! Specification representations for synthesis

use chronos_core::{Expr, ExprId, Interner, SymbolId, ExprBuilder};
use std::sync::Arc;
use std::collections::HashMap;

use crate::{Spec, Example, TypeSig, Type, Value};

/// Convert between specification formats
pub fn examples_to_logical(interner: Arc<Interner>, examples: &[Example]) -> ExprId {
    let builder = ExprBuilder::new(Arc::clone(&interner));
    let mut formula = builder.int(1); // true

    for ex in examples {
        let mut ex_formula = builder.int(1);
        for (i, input) in ex.inputs.iter().enumerate() {
            let input_expr = value_to_expr(Arc::clone(&interner), input);
            let var = builder.symbol(&format!("x{}", i));
            ex_formula = builder.and(ex_formula, builder.eq(var, input_expr));
        }
        let output_expr = value_to_expr(Arc::clone(&interner), &ex.output);
        let ret_var = builder.symbol("ret");
        ex_formula = builder.and(ex_formula, builder.eq(ret_var, output_expr));
        formula = builder.and(formula, ex_formula);
    }

    formula
}

pub fn logical_to_sketch(interner: Arc<Interner>, formula: ExprId) -> ExprId {
    // Convert logical formula to program sketch with holes
    formula
}

pub fn sketch_to_examples(interner: Arc<Interner>, sketch: ExprId, num_examples: usize) -> Vec<Example> {
    // Generate examples from sketch by filling holes
    Vec::new()
}

/// Specification normalization
pub fn normalize_spec(spec: Spec) -> Spec {
    match spec {
        Spec::Examples(exs) => Spec::Examples(normalize_examples(exs)),
        Spec::Logical(f) => Spec::Logical(f),
        Spec::TypeSignature(ts) => Spec::TypeSignature(normalize_typesig(ts)),
        Spec::Sketch(s) => Spec::Sketch(s),
        Spec::IO(ios) => Spec::IO(normalize_io(ios)),
    }
}

fn normalize_examples(examples: Vec<Example>) -> Vec<Example> {
    // Remove duplicates, sort
    examples
}

fn normalize_typesig(ts: TypeSig) -> TypeSig {
    TypeSig {
        name: ts.name,
        args: ts.args,
        ret: ts.ret,
    }
}

fn normalize_io(io: Vec<(Vec<Value>, Value)>) -> Vec<(Vec<Value>, Value)> {
    io
}

/// Type inference for specifications
pub fn infer_types(interner: Arc<Interner>, spec: &Spec) -> Option<TypeSig> {
    match spec {
        Spec::Examples(examples) => {
            if examples.is_empty() { return None; }
            let first = &examples[0];
            Some(TypeSig {
                name: "synthesized".to_string(),
                args: first.inputs.iter().map(|v| value_type(v)).collect(),
                ret: value_type(&first.output),
            })
        }
        Spec::TypeSignature(ts) => Some(ts.clone()),
        Spec::IO(ios) => {
            if ios.is_empty() { return None; }
            let (inputs, output) = &ios[0];
            Some(TypeSig {
                name: "synthesized".to_string(),
                args: inputs.iter().map(value_type).collect(),
                ret: value_type(output),
            })
        }
        _ => None,
    }
}

fn value_type(value: &Value) -> Type {
    match value {
        Value::Int(_) => Type::Int,
        Value::Bool(_) => Type::Bool,
        Value::Real(_) => Type::Real,
        Value::String(_) => Type::String,
        Value::List(vs) => {
            if vs.is_empty() { Type::List(Box::new(Type::Int)) }
            else { Type::List(Box::new(value_type(&vs[0]))) }
        }
    }
}

/// Convert value to expression
fn value_to_expr(interner: Arc<Interner>, value: &Value) -> ExprId {
    match value {
        Value::Int(i) => interner.parse(&i.to_string()).unwrap(),
        Value::Bool(b) => interner.parse(if *b { "true" } else { "false" }).unwrap(),
        Value::Real(f) => interner.parse(&f.to_string()).unwrap(),
        Value::String(s) => interner.parse(&format!("\"{}\"", s)).unwrap(),
        Value::List(vs) => {
            let elems: Vec<String> = vs.iter().map(|v| chronos_core::pretty::to_ascii(&interner, value_to_expr(Arc::clone(&interner), v))).collect();
            interner.parse(&format!("[{}]", elems.join(","))).unwrap()
        }
    }
}

/// Specification weakening/strengthening
pub fn weaken_spec(spec: Spec) -> Spec {
    match spec {
        Spec::Examples(exs) => Spec::Examples(exs.into_iter().take(exs.len() / 2).collect()),
        Spec::Logical(f) => Spec::Logical(f), // Would weaken formula
        Spec::TypeSignature(ts) => Spec::TypeSignature(ts),
        Spec::Sketch(s) => Spec::Sketch(s),
        Spec::IO(ios) => Spec::IO(ios.into_iter().take(ios.len() / 2).collect()),
    }
}

pub fn strengthen_spec(spec: Spec) -> Spec {
    // Add more constraints
    spec
}

/// Specification equivalence checking
pub fn specs_equivalent(spec1: &Spec, spec2: &Spec) -> bool {
    // Check if two specifications are equivalent
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;
    use crate::{Example, Value};

    #[test]
    fn test_examples_to_logical() {
        let interner = Arc::new(Interner::new());
        let examples = vec![
            Example { inputs: vec![Value::Int(1), Value::Int(2)], output: Value::Int(3) },
            Example { inputs: vec![Value::Int(2), Value::Int(3)], output: Value::Int(5) },
        ];
        let formula = examples_to_logical(Arc::clone(&interner), &examples);
        assert!(chronos_core::pretty::to_ascii(&interner, formula).contains("x0"));
    }

    #[test]
    fn test_infer_types() {
        let interner = Arc::new(Interner::new());
        let examples = vec![
            Example { inputs: vec![Value::Int(1), Value::Int(2)], output: Value::Int(3) },
        ];
        let spec = Spec::Examples(examples);
        let ts = infer_types(Arc::clone(&interner), &spec).unwrap();
        assert_eq!(ts.args, vec![Type::Int, Type::Int]);
        assert_eq!(ts.ret, Type::Int);
    }
}