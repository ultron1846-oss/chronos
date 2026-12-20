// Fable integration for proof crate
// Re-exports Fable neural engine from neural crate

#[cfg(feature = "fable")]
pub use chronos_neural::fable::{FableNeuralEngine, FableConfig, FableClient, FableError, ReasoningEffort};

#[cfg(feature = "local_ai")]
pub use chronos_neural::local_ai::{LocalAIEngine, LocalAIConfig, LocalAIError, LocalModelType, ReasoningEffort, LocalAIReasoningResult, ParsedChronosCommand};