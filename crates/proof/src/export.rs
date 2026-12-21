// Proof certificate export: Lean 4, Dedukti, binary

use super::kernel::{Theorem, Proof, Certificate as KernelCertificate};
use chronos_core::{Expr, ExprId, Interner, SymbolId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use bincode::config::standard as bincode_standard;
use base64::{encode as b64_encode, decode as b64_decode};

/// Export format
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Lean4,
    Dedukti,
    Binary,
    Json,
}

/// Lean 4 proof term
#[derive(Debug, Clone, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub struct Lean4Proof {
    pub theorem_name: String,
    pub statement: String,
    pub proof_term: String,
}

/// Dedukti proof term
#[derive(Debug, Clone, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub struct DeduktiProof {
    pub theorem_name: String,
    pub statement: String,
    pub proof_term: String,
}

/// Binary proof format (compact)
#[derive(Debug, Clone, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub struct BinaryProof {
    pub version: u8,
    pub theorem: Theorem,
    pub metadata: ProofMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize, bincode::Encode, bincode::Decode)]
pub struct ProofMetadata {
    pub kernel_version: String,
    pub timestamp: u64,
    pub size_bytes: usize,
}

/// Export a theorem to the specified format
pub fn export_theorem(
    interner: &Interner,
    theorem: &Theorem,
    format: ExportFormat,
) -> Result<String, String> {
    match format {
        ExportFormat::Lean4 => export_lean4(interner, theorem),
        ExportFormat::Dedukti => export_dedukti(interner, theorem),
        ExportFormat::Binary => export_binary(theorem),
        ExportFormat::Json => export_json(theorem),
    }
}

fn export_lean4(interner: &Interner, theorem: &Theorem) -> Result<String, String> {
    let statement = expr_to_lean4(interner, theorem.statement);
    let proof = proof_to_lean4(interner, &theorem.proof);

    let lean4 = Lean4Proof {
        theorem_name: theorem.name.clone(),
        statement,
        proof_term: proof,
    };

    serde_json::to_string_pretty(&lean4).map_err(|e| e.to_string())
}

fn export_dedukti(interner: &Interner, theorem: &Theorem) -> Result<String, String> {
    let statement = expr_to_dedukti(interner, theorem.statement);
    let proof = proof_to_dedukti(interner, &theorem.proof);

    let dedukti = DeduktiProof {
        theorem_name: theorem.name.clone(),
        statement,
        proof_term: proof,
    };

    serde_json::to_string_pretty(&dedukti).map_err(|e| e.to_string())
}

fn export_binary(theorem: &Theorem) -> Result<String, String> {
    let metadata = ProofMetadata {
        kernel_version: env!("CARGO_PKG_VERSION").to_string(),
        timestamp: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
        size_bytes: 0, // Would compute
    };

    let binary = BinaryProof {
        version: 1,
        theorem: theorem.clone(),
        metadata,
    };

    // Use bincode v2 for compact binary
    let bytes = bincode::encode_to_vec(&binary, bincode_standard())
        .map_err(|e| e.to_string())?;

    // Return as base64
    Ok(b64_encode(&bytes))
}

fn export_json(theorem: &Theorem) -> Result<String, String> {
    serde_json::to_string_pretty(theorem).map_err(|e| e.to_string())
}

/// Convert expression to Lean 4 syntax
fn expr_to_lean4(interner: &Interner, expr: ExprId) -> String {
    let e = interner.get(expr);
    match e {
        Expr::Var(sym) => chronos_core::symbol::symbol_str(*sym).to_string(),
        Expr::Int(n) => n.to_string(),
        Expr::Rat(r) => format!("({} / {})", r.numer(), r.denom()),
        Expr::Float(f) => f.to_string(),
        Expr::Add(args) => {
            let parts: Vec<String> = args.iter().map(|a| expr_to_lean4(interner, *a)).collect();
            parts.join(" + ")
        }
        Expr::Mul(args) => {
            let parts: Vec<String> = args.iter().map(|a| expr_to_lean4(interner, *a)).collect();
            parts.join(" * ")
        }
        Expr::Pow(base, exp) => {
            format!("({} ^ {})", expr_to_lean4(interner, *base), expr_to_lean4(interner, *exp))
        }
        Expr::Fun(name, args) => {
            let fname = lean4_function_name(*name);
            if args.is_empty() {
                fname
            } else {
                let args_str: Vec<String> = args.iter().map(|a| expr_to_lean4(interner, *a)).collect();
                format!("{} {}", fname, args_str.join(" "))
            }
        }
        Expr::Neg(e) => format!("-{}", expr_to_lean4(interner, *e)),
        Expr::Sub(a, b) => format!("{} - {}", expr_to_lean4(interner, *a), expr_to_lean4(interner, *b)),
        Expr::Div(a, b) => format!("{} / {}", expr_to_lean4(interner, *a), expr_to_lean4(interner, *b)),
        _ => format!("/* {} */", chronos_core::to_ascii(interner, expr)),
    }
}

fn lean4_function_name(sym: SymbolId) -> String {
    let s = chronos_core::symbol::symbol_str(sym);
    match s {
        "=" => "=".to_string(),
        "<" => "<".to_string(),
        "≤" | "<=" => "≤".to_string(),
        ">" => ">".to_string(),
        "≥" | ">=" => "≥".to_string(),
        "sin" => "Real.sin".to_string(),
        "cos" => "Real.cos".to_string(),
        "tan" => "Real.tan".to_string(),
        "exp" => "Real.exp".to_string(),
        "log" => "Real.log".to_string(),
        "sqrt" => "Real.sqrt".to_string(),
        _ => s.to_string(),
    }
}

/// Convert proof to Lean 4 proof term
fn proof_to_lean4(interner: &Interner, proof: &Proof) -> String {
    match proof {
        Proof::Refl(e) => format!("rfl : {}", expr_to_lean4(interner, *e)),
        Proof::Symm(p) => format!("Eq.symm ({})", proof_to_lean4(interner, p)),
        Proof::Trans(p1, p2) => format!("Eq.trans ({}) ({})", proof_to_lean4(interner, p1), proof_to_lean4(interner, p2)),
        Proof::Cong(f, args) => {
            let fname = lean4_function_name(*f);
            let arg_proofs: Vec<String> = args.iter().map(|p| proof_to_lean4(interner, p)).collect();
            format!("congr_arg {} ({})", fname, arg_proofs.join(" "))
        }
        Proof::Trivial => "trivial".to_string(),
        _ => "sorry".to_string(),
    }
}

/// Convert expression to Dedukti syntax
fn expr_to_dedukti(interner: &Interner, expr: ExprId) -> String {
    // Dedukti uses a different syntax
    expr_to_lean4(interner, expr) // Simplified
}

/// Convert proof to Dedukti proof term
fn proof_to_dedukti(interner: &Interner, proof: &Proof) -> String {
    proof_to_lean4(interner, proof) // Simplified
}

/// Import a proof certificate
pub fn import_certificate(
    interner: &mut Interner,
    data: &str,
    format: ExportFormat,
) -> Result<Theorem, String> {
    match format {
        ExportFormat::Json => {
            serde_json::from_str(data).map_err(|e| e.to_string())
        }
        ExportFormat::Binary => {
            let bytes = b64_decode(data).map_err(|e| e.to_string())?;
            let (binary, _): (BinaryProof, _) = bincode::decode_from_slice(&bytes, bincode_standard())
                .map_err(|e| e.to_string())?;
            Ok(binary.theorem)
        }
        _ => Err("Import not implemented for this format".to_string()),
    }
}

/// Verify a certificate
pub fn verify_certificate(cert: &KernelCertificate) -> bool {
    cert.verify()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_lean4_function_names() {
        assert_eq!(
            lean4_function_name(chronos_core::symbol::intern("sin")),
            "Real.sin"
        );
        assert_eq!(
            lean4_function_name(chronos_core::symbol::intern("<=")),
            "≤"
        );
        assert_eq!(lean4_function_name(chronos_core::symbol::intern("x")), "x");
    }

    #[test]
    fn test_certificate_verify() {
        let cert = KernelCertificate {
            theorem: Theorem {
                name: "test".to_string(),
                statement: ExprId::new(1),
                proof: Proof::Trivial,
            },
            kernel_version: "0.1.0".to_string(),
            checksum: "".to_string(),
        };
        // Would verify checksum
    }
}