// LCF-style proof kernel and tactic language for Chronos symbolic AI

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
pub use export::{export_theorem, import_certificate, verify_certificate, ExportFormat};
pub use kernel::{Kernel, Proof, Theorem, KernelError, Certificate as KernelCertificate};
pub use linarith::{linarith, FourierMotzkin, LinIneq, Relation, LinArithExpr, expr_to_linarith, expr_to_linineq, extract_vars_from_expr, extract_vars_from_exprs};
pub use norm_num::{norm_num, NormNum};
pub use ring_field::{ring_tactic, field_tactic, poly_eq, groebner_tactic};
#[cfg(feature = "simplify")]
pub use ring_field::{RingNormalizer, FieldNormalizer};
pub use tactic::{TacticInterpreter, ProofBuilder, parse_tactic_script, Tactic, TacticState, Goal, TacticResult};
pub use chronos_core::ProofStep;
#[cfg(feature = "local_ai")]
pub use local_ai::{LocalAIEngine, LocalAIConfig, LocalAIError, LocalModelType, ReasoningEffort, LocalAIReasoningResult, ParsedChronosCommand, LocalAIMessage};

use chronos_core::{ExprId, Interner};

/// Prove a theorem using the kernel
pub fn prove(kernel: &mut Kernel, proof: &Proof) -> Result<Theorem, KernelError> {
    kernel.check(proof)
}

/// Create a proof certificate
pub fn certify(theorem: Theorem) -> KernelCertificate {
    KernelCertificate::from_theorem(theorem)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_kernel_basic() {
        let interner = Interner::new();
        let mut kernel = Kernel::new(interner);
        let proof = Proof::Trivial;

        let result = kernel.check(&proof);
        assert!(result.is_ok());
    }
}