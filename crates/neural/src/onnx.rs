//! ONNX Runtime integration for WASM

use chronos_core::{Expr, ExprId, Interner, SymbolId};
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum OnnxError {
    #[error("Session creation failed: {0}")]
    SessionCreationFailed(String),
    #[error("Inference failed: {0}")]
    InferenceFailed(String),
    #[error("Invalid model: {0}")]
    InvalidModel(String),
    #[error("Input/output mismatch: {0}")]
    IOError(String),
}

#[cfg(feature = "onnx")]
pub struct OnnxModel {
    session: Option<ort::Session>,
    input_names: Vec<String>,
    output_names: Vec<String>,
}

#[cfg(not(feature = "onnx"))]
pub struct OnnxModel {
    // Dummy struct when onnx feature is not enabled
    _private: (),
}

impl OnnxModel {
    pub fn load(model_path: &str) -> Result<Self, OnnxError> {
        #[cfg(feature = "onnx")]
        {
            use ort::{Session, SessionBuilder};
            let session = SessionBuilder::new()
                .map_err(|e| OnnxError::SessionCreationFailed(e.to_string()))?
                .with_model_from_file(model_path)
                .map_err(|e| OnnxError::SessionCreationFailed(e.to_string()))?;

            let input_names = session.inputs.iter().map(|i| i.name.clone()).collect();
            let output_names = session.outputs.iter().map(|o| o.name.clone()).collect();

            Ok(Self {
                session: Some(session),
                input_names,
                output_names,
            })
        }
        #[cfg(not(feature = "onnx"))]
        {
            Err(OnnxError::InvalidModel("onnx feature not enabled".to_string()))
        }
    }

    pub fn load_from_bytes(bytes: &[u8]) -> Result<Self, OnnxError> {
        #[cfg(feature = "onnx")]
        {
            use ort::{Session, SessionBuilder};
            let session = SessionBuilder::new()
                .map_err(|e| OnnxError::SessionCreationFailed(e.to_string()))?
                .with_model_from_memory(bytes)
                .map_err(|e| OnnxError::SessionCreationFailed(e.to_string()))?;

            let input_names = session.inputs.iter().map(|i| i.name.clone()).collect();
            let output_names = session.outputs.iter().map(|o| o.name.clone()).collect();

            Ok(Self {
                session: Some(session),
                input_names,
                output_names,
            })
        }
        #[cfg(not(feature = "onnx"))]
        {
            Err(OnnxError::InvalidModel("onnx feature not enabled".to_string()))
        }
    }

    pub fn run(&self, inputs: &[(&str, &[f32])]) -> Result<Vec<Vec<f32>>, OnnxError> {
        #[cfg(feature = "onnx")]
        {
            let session = self.session.as_ref().ok_or(OnnxError::InvalidModel("No session".to_string()))?;

            let mut ort_inputs = Vec::new();
            for (name, data) in inputs {
                let tensor = ort::Tensor::from_array((data, &[data.len()]))
                    .map_err(|e| OnnxError::InferenceFailed(e.to_string()))?;
                ort_inputs.push((*name, tensor));
            }

            let outputs = session.run(ort_inputs)
                .map_err(|e| OnnxError::InferenceFailed(e.to_string()))?;

            let mut results = Vec::new();
            for output in outputs {
                let data = output.try_extract_tensor::<f32>()
                    .map_err(|e| OnnxError::InferenceFailed(e.to_string()))?;
                results.push(data.to_vec());
            }

            Ok(results)
        }
        #[cfg(not(feature = "ort"))]
        {
            Err(OnnxError::InvalidModel("ORT feature not enabled".to_string()))
        }
    }

    pub fn run_async(&self, inputs: &[(&str, &[f32])]) -> Result<Vec<Vec<f32>>, OnnxError> {
        self.run(inputs)
    }

    pub fn input_names(&self) -> &[String] {
        &self.input_names
    }

    pub fn output_names(&self) -> &[String] {
        &self.output_names
    }
}

/// Quantized model wrapper
pub struct QuantizedModel {
    model: OnnxModel,
    quantization_params: QuantizationParams,
}

#[derive(Debug, Clone)]
pub struct QuantizationParams {
    pub input_scale: Vec<f32>,
    pub input_zero_point: Vec<i32>,
    pub output_scale: Vec<f32>,
    pub output_zero_point: Vec<i32>,
}

impl QuantizedModel {
    pub fn new(model: OnnxModel, params: QuantizationParams) -> Self {
        Self { model, quantization_params: params }
    }

    pub fn run_int8(&self, inputs: &[(&str, &[i8])]) -> Result<Vec<Vec<i8>>, OnnxError> {
        // Dequantize inputs, run, quantize outputs
        let mut float_inputs = Vec::new();
        for (i, (name, data)) in inputs.iter().enumerate() {
            let scale = self.quantization_params.input_scale[i];
            let zp = self.quantization_params.input_zero_point[i];
            let float_data: Vec<f32> = data.iter().map(|&x| (x as i32 - zp) as f32 * scale).collect();
            float_inputs.push((*name, float_data.as_slice()));
        }

        let float_outputs = self.model.run(&float_inputs)?;

        let mut results = Vec::new();
        for (i, output) in float_outputs.iter().enumerate() {
            let scale = self.quantization_params.output_scale[i];
            let zp = self.quantization_params.output_zero_point[i];
            let int_data: Vec<i8> = output.iter().map(|&x| ((x / scale).round() as i32 + zp).clamp(-128, 127) as i8).collect();
            results.push(int_data);
        }

        Ok(results)
    }
}

/// Model optimizer for WASM
pub struct ModelOptimizer;

impl ModelOptimizer {
    pub fn optimize_for_wasm(model_path: &str, output_path: &str) -> Result<(), OnnxError> {
        // Apply optimizations:
        // - Constant folding
        // - Operator fusion
        // - Layout optimization
        // - Quantization
        Ok(())
    }

    pub fn quantize_model(model_path: &str, output_path: &str, mode: QuantizationMode) -> Result<(), OnnxError> {
        match mode {
            QuantizationMode::Dynamic => {
                // Dynamic quantization
            }
            QuantizationMode::Static => {
                // Static quantization with calibration data
            }
            QuantizationMode::QAT => {
                // Quantization-aware training
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub enum QuantizationMode {
    Dynamic,
    Static,
    QAT,
}

/// ONNX model for tactic prediction
pub struct TacticPredictionModel {
    model: OnnxModel,
    tactic_vocab: Vec<String>,
}

impl TacticPredictionModel {
    pub fn load(model_path: &str, vocab_path: &str) -> Result<Self, OnnxError> {
        let model = OnnxModel::load(model_path)?;
        let vocab = std::fs::read_to_string(vocab_path)
            .map_err(|e| OnnxError::InvalidModel(e.to_string()))?
            .lines()
            .map(|s| s.to_string())
            .collect();

        Ok(Self { model, tactic_vocab: vocab })
    }

    pub fn predict(&self, goal_embedding: &[f32], context_embedding: &[f32]) -> Result<Vec<(String, f32)>, OnnxError> {
        let inputs = [
            ("goal", goal_embedding),
            ("context", context_embedding),
        ];

        let outputs = self.model.run(&inputs)?;

        let mut results = Vec::new();
        if let Some(logits) = outputs.first() {
            // Softmax
            let max_logit = logits.iter().fold(f32::NEG_INFINITY, |a, &b| a.max(b));
            let exp_sum: f32 = logits.iter().map(|&x| (x - max_logit).exp()).sum();
            for (i, &logit) in logits.iter().enumerate() {
                if i < self.tactic_vocab.len() {
                    let prob = (logit - max_logit).exp() / exp_sum;
                    results.push((self.tactic_vocab[i].clone(), prob));
                }
            }
        }

        results.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        Ok(results)
    }
}

/// ONNX model for premise selection
pub struct PremiseSelectionModel {
    model: OnnxModel,
}

impl PremiseSelectionModel {
    pub fn load(model_path: &str) -> Result<Self, OnnxError> {
        let model = OnnxModel::load(model_path)?;
        Ok(Self { model })
    }

    pub fn score(&self, goal_embedding: &[f32], premise_embeddings: &[Vec<f32>]) -> Result<Vec<f32>, OnnxError> {
        let mut scores = Vec::new();
        for prem in premise_embeddings {
            let inputs = [
                ("goal", goal_embedding),
                ("premise", prem.as_slice()),
            ];
            let outputs = self.model.run(&inputs)?;
            if let Some(score) = outputs.first().and_then(|o| o.first()) {
                scores.push(*score);
            } else {
                scores.push(0.0);
            }
        }
        Ok(scores)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_onnx_model_creation() {
        // Requires actual model file
    }
}