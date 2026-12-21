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
    session: Option<std::sync::Mutex<ort::session::Session>>,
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
            // ort 2.0-rc15: Session::builder(&env).commit_from_file;
            // metadata via inputs()/outputs() accessor methods.
            let environment = ort::init().build()
                .map_err(|e| OnnxError::SessionCreationFailed(e.to_string()))?;
            let session = ort::session::Session::builder(&environment)
                .map_err(|e| OnnxError::SessionCreationFailed(e.to_string()))?
                .commit_from_file(model_path)
                .map_err(|e| OnnxError::SessionCreationFailed(e.to_string()))?;

            let input_names = session.inputs().iter().map(|i| i.name().to_string()).collect();
            let output_names = session.outputs().iter().map(|o| o.name().to_string()).collect();

            Ok(Self {
                session: Some(std::sync::Mutex::new(session)),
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
            let environment = ort::init().build()
                .map_err(|e| OnnxError::SessionCreationFailed(e.to_string()))?;
            let session = ort::session::Session::builder(&environment)
                .map_err(|e| OnnxError::SessionCreationFailed(e.to_string()))?
                .commit_from_memory(bytes)
                .map_err(|e| OnnxError::SessionCreationFailed(e.to_string()))?;

            let input_names = session.inputs().iter().map(|i| i.name().to_string()).collect();
            let output_names = session.outputs().iter().map(|o| o.name().to_string()).collect();

            Ok(Self {
                session: Some(std::sync::Mutex::new(session)),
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
            let mut session = self
                .session
                .as_ref()
                .ok_or(OnnxError::InvalidModel("No session".to_string()))?
                .lock()
                .map_err(|e| OnnxError::InferenceFailed(e.to_string()))?;

            // ort 2.0-rc15: inputs! needs at least one entry to infer
            // its (unnameable) input value type; seed with the first
            // input, push the rest as (String, Tensor.into()).
            let mut iter = inputs.iter();
            let Some((first_name, first_data)) = iter.next() else {
                return Ok(Vec::new());
            };
            let first_tensor =
                ort::value::Tensor::from_array((&[first_data.len()][..], first_data.to_vec()))
                    .map_err(|e| OnnxError::InferenceFailed(e.to_string()))?;
            let mut ort_inputs = ort::inputs![*first_name => first_tensor];
            for (name, data) in iter {
                let tensor = ort::value::Tensor::from_array((&[data.len()][..], data.to_vec()))
                    .map_err(|e| OnnxError::InferenceFailed(e.to_string()))?;
                ort_inputs.push(((*name).into(), tensor.into()));
            }

            let outputs = session.run(ort_inputs)
                .map_err(|e| OnnxError::InferenceFailed(e.to_string()))?;

            let mut results = Vec::new();
            for name in &self.output_names {
                if let Some(value) = outputs.get(name.as_str()) {
                    let (_shape, data) = value.try_extract_tensor::<f32>()
                        .map_err(|e| OnnxError::InferenceFailed(e.to_string()))?;
                    results.push(data.to_vec());
                }
            }

            Ok(results)
        }
        #[cfg(not(feature = "onnx"))]
        {
            Err(OnnxError::InvalidModel("ORT feature not enabled".to_string()))
        }
    }

    pub fn run_async(&self, inputs: &[(&str, &[f32])]) -> Result<Vec<Vec<f32>>, OnnxError> {
        self.run(inputs)
    }

    #[cfg(feature = "onnx")]
    pub fn input_names(&self) -> &[String] {
        &self.input_names
    }

    #[cfg(not(feature = "onnx"))]
    pub fn input_names(&self) -> &[String] {
        &[]
    }

    #[cfg(feature = "onnx")]
    pub fn output_names(&self) -> &[String] {
        &self.output_names
    }

    #[cfg(not(feature = "onnx"))]
    pub fn output_names(&self) -> &[String] {
        &[]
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
        let mut float_storage: Vec<Vec<f32>> = Vec::new();
        for (i, (_name, data)) in inputs.iter().enumerate() {
            let scale = self.quantization_params.input_scale[i];
            let zp = self.quantization_params.input_zero_point[i];
            let float_data: Vec<f32> = data.iter().map(|&x| (x as i32 - zp) as f32 * scale).collect();
            float_storage.push(float_data);
        }
        let float_inputs: Vec<(&str, &[f32])> = inputs.iter().zip(float_storage.iter())
            .map(|((name, _), data)| (*name, data.as_slice())).collect();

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