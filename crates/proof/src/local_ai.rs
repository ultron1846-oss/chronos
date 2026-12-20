// Local AI integration for proof crate
// Re-exports Local AI neural engine from neural crate

#[cfg(feature = "local_ai")]
pub use chronos_neural::local_ai::{LocalAIEngine, LocalAIConfig, LocalAIError, LocalModelType, ReasoningEffort, LocalAIReasoningResult, ParsedChronosCommand, LocalAIMessage};