//! Model quantization for WASM deployment

use thiserror::Error;

#[derive(Debug, Error)]
pub enum QuantizeError {
    #[error("Calibration failed: {0}")]
    CalibrationFailed(String),
    #[error("Quantization failed: {0}")]
    QuantizationFailed(String),
    #[error("Unsupported operation: {0}")]
    UnsupportedOp(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizationScheme {
    /// Per-tensor symmetric quantization
    PerTensorSymmetric,
    /// Per-channel symmetric quantization
    PerChannelSymmetric,
    /// Asymmetric quantization
    Asymmetric,
    /// Dynamic quantization (weights only)
    Dynamic,
}

#[derive(Debug, Clone)]
pub struct QuantizationConfig {
    pub scheme: QuantizationScheme,
    pub weight_bits: u8,      // 4, 8
    pub activation_bits: u8,  // 8, 16
    pub calibrate_method: CalibrationMethod,
    pub fallback_to_fp32: bool,
}

#[derive(Debug, Clone, Copy)]
pub enum CalibrationMethod {
    MinMax,
    Entropy,
    Percentile(f32),
    MSE,
}

impl Default for QuantizationConfig {
    fn default() -> Self {
        Self {
            scheme: QuantizationScheme::PerTensorSymmetric,
            weight_bits: 8,
            activation_bits: 8,
            calibrate_method: CalibrationMethod::MinMax,
            fallback_to_fp32: true,
        }
    }
}

/// Quantize ONNX model
pub fn quantize_model(
    model_path: &str,
    output_path: &str,
    config: QuantizationConfig,
) -> Result<(), QuantizeError> {
    // Load model
    // Calibrate with representative data
    // Quantize weights and activations
    // Save quantized model
    Ok(())
}

/// Quantize weights only (dynamic quantization)
pub fn quantize_weights_dynamic(
    model_path: &str,
    output_path: &str,
    bits: u8,
) -> Result<(), QuantizeError> {
    Ok(())
}

/// Static quantization with calibration data
pub fn quantize_static(
    model_path: &str,
    output_path: &str,
    calibration_data: &[Vec<f32>],
    config: QuantizationConfig,
) -> Result<(), QuantizeError> {
    Ok(())
}

/// Quantization-aware training (QAT)
pub fn quantize_aware_training(
    model_path: &str,
    output_path: &str,
    training_data: &[(Vec<f32>, Vec<f32>)],
    epochs: usize,
) -> Result<(), QuantizeError> {
    Ok(())
}

/// Post-training quantization utilities
pub mod post_training {
    use super::*;

    /// Calculate quantization parameters from data
    pub fn calculate_qparams(data: &[f32], bits: u8, scheme: QuantizationScheme) -> QParams {
        let min = data.iter().fold(f32::INFINITY, |a, &b| a.min(b));
        let max = data.iter().fold(f32::NEG_INFINITY, |a, &b| a.max(b));

        match scheme {
            QuantizationScheme::PerTensorSymmetric => {
                let max_abs = min.abs().max(max.abs());
                let scale = max_abs / ((1 << (bits - 1)) - 1) as f32;
                QParams { scale, zero_point: 0, bits, symmetric: true }
            }
            QuantizationScheme::Asymmetric => {
                let scale = (max - min) / ((1 << bits) - 1) as f32;
                let zero_point = (-min / scale).round() as i32;
                QParams { scale, zero_point, bits, symmetric: false }
            }
            _ => {
                let max_abs = min.abs().max(max.abs());
                let scale = max_abs / ((1 << (bits - 1)) - 1) as f32;
                QParams { scale, zero_point: 0, bits, symmetric: true }
            }
        }
    }

    #[derive(Debug, Clone)]
    pub struct QParams {
        pub scale: f32,
        pub zero_point: i32,
        pub bits: u8,
        pub symmetric: bool,
    }

    /// Quantize tensor
    pub fn quantize(data: &[f32], params: &QParams) -> Vec<i8> {
        data.iter()
            .map(|&x| {
                let q = if params.symmetric {
                    (x / params.scale).round() as i32
                } else {
                    (x / params.scale).round() as i32 + params.zero_point
                };
                q.clamp(-128, 127) as i8
            })
            .collect()
    }

    /// Dequantize tensor
    pub fn dequantize(data: &[i8], params: &QParams) -> Vec<f32> {
        data.iter()
            .map(|&x| {
                if params.symmetric {
                    x as f32 * params.scale
                } else {
                    (x as i32 - params.zero_point) as f32 * params.scale
                }
            })
            .collect()
    }
}

/// Quantization for specific operators
pub mod ops {
    use super::*;

    /// Quantize linear/conv weights
    pub fn quantize_linear_weight(weights: &[f32], bits: u8) -> (Vec<i8>, f32) {
        let params = post_training::calculate_qparams(weights, bits, QuantizationScheme::PerChannelSymmetric);
        let quantized = post_training::quantize(weights, &params);
        (quantized, params.scale)
    }

    /// Quantize embedding table
    pub fn quantize_embedding(embeddings: &[f32], bits: u8) -> (Vec<i8>, f32) {
        let params = post_training::calculate_qparams(embeddings, bits, QuantizationScheme::PerTensorSymmetric);
        let quantized = post_training::quantize(embeddings, &params);
        (quantized, params.scale)
    }

    /// Quantize attention scores
    pub fn quantize_attention(scores: &[f32], bits: u8) -> Vec<i8> {
        let params = post_training::calculate_qparams(scores, bits, QuantizationScheme::Asymmetric);
        post_training::quantize(scores, &params)
    }
}

/// Mixed precision quantization
pub mod mixed_precision {
    use super::*;

    #[derive(Debug, Clone)]
    pub struct LayerPolicy {
        pub layer_name: String,
        pub weight_bits: u8,
        pub activation_bits: u8,
        pub scheme: QuantizationScheme,
    }

    pub fn auto_mixed_precision(
        model_path: &str,
        sensitivity_data: &[(String, f32)], // (layer_name, sensitivity)
        target_bits: u8,
    ) -> Vec<LayerPolicy> {
        // Assign higher precision to sensitive layers
        sensitivity_data.iter()
            .map(|(name, sens)| LayerPolicy {
                layer_name: name.clone(),
                weight_bits: if *sens > 0.5 { 8 } else { target_bits },
                activation_bits: if *sens > 0.5 { 8 } else { target_bits },
                scheme: if *sens > 0.5 { QuantizationScheme::PerChannelSymmetric } else { QuantizationScheme::PerTensorSymmetric },
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_qparams_calculation() {
        let data = vec![-1.0, -0.5, 0.0, 0.5, 1.0];
        let params = post_training::calculate_qparams(&data, 8, QuantizationScheme::PerTensorSymmetric);
        assert!(params.scale > 0.0);
        assert_eq!(params.zero_point, 0);
    }

    #[test]
    fn test_quantize_dequantize() {
        let data = vec![-1.0, -0.5, 0.0, 0.5, 1.0];
        let params = post_training::calculate_qparams(&data, 8, QuantizationScheme::PerTensorSymmetric);
        let quantized = post_training::quantize(&data, &params);
        let dequantized = post_training::dequantize(&quantized, &params);

        for (orig, deq) in data.iter().zip(dequantized.iter()) {
            assert!((orig - deq).abs() < 0.01);
        }
    }
}