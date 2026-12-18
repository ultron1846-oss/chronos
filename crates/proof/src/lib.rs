// LCF-style proof kernel and tactic language for Ultron symbolic AI

#![warn(missing_docs)]

pub mod explain;
pub mod export;
pub mod kernel;
pub mod linarith;
pub mod norm_num;
pub mod ring_field;
pub mod tactic;
#[cfg(feature = "fable")]
pub mod fable;
#[cfg(feature = "local_ai")]
pub mod local_ai;

pub use explain::{explain_proof, render_explanation, ExplainFormat, Explanation};
pub use export::{export_theorem, import_certificate, verify_certificate, ExportFormat, Certificate};
pub use kernel::{Kernel, Proof, Theorem, KernelError, Certificate as KernelCertificate};
pub use linarith::{linarith, FourierMotzkin, LinIneq, Relation, LinArithExpr, expr_to_linarith, expr_to_linineq, extract_vars_from_expr, extract_vars_from_exprs, negate_inequality};
pub use norm_num::{norm_num, NormNum};
pub use ring_field::{ring_tactic, field_tactic, poly_eq, groebner_tactic, RingNormalizer, FieldNormalizer};
pub use tactic::{TacticInterpreter, ProofBuilder, parse_tactic_script, Tactic, TacticState, Goal, TacticResult, ProofSketch, ProofStep};
#[cfg(feature = "local_ai")]
pub use local_ai::{LocalAIEngine, LocalAIConfig, LocalAIError, LocalModelType, ReasoningEffort, LocalAIReasoningResult, ParsedUltronCommand, LocalAIMessage};

use ultron_core::{ExprId, Interner};

/// Prove a theorem using the kernel
pub fn prove(kernel: &Kernel, proof: &Proof) -> Result<Theorem, super::kernel::KernelError> {
    kernel.check(proof)
}

/// Create a proof certificate
pub fn certify(theorem: Theorem) -> super::kernel::Certificate {
    super::kernel::Certificate::from_theorem(theorem)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ultron_core::Interner;

    #[test]
    fn test_kernel_basic() {
        let interner = Interner::new();
        let kernel = Kernel::new(interner);
        let proof = Proof::Trivial;

        let result = kernel.check(&proof);
        assert!(result.is_ok());
    }
}