#!/usr/bin/env bash
# Download the small local AI commander model for Chronos.
#
# The commander is an *existing* small instruct model run locally via
# ONNX — SmolLM2-135M-Instruct (INT4, ~80MB) by default. Chronos asks
# it to emit one JSON command (differentiate/integrate/simplify/...),
# validates that command, and executes it with the normal math engines.
# See docs/ai-commander.md.
#
# Usage:
#   scripts/download-ai-model.sh
#
# Overrides:
#   CHRONOS_AI_DIR       where to put the files        (default: models/)
#   CHRONOS_AI_HF_REPO   Hugging Face repo to download (default: the
#                        onnx-community SmolLM2-135M-Instruct ONNX mirror)
#   CHRONOS_AI_ONNX_FILE path of the .onnx in that repo
#                        (default: onnx/model_quantized.onnx)
#   CHRONOS_AI_TOKENIZER_REPO repo to fetch tokenizer.json from
#                        (default: HuggingFaceTB/SmolLM2-135M-Instruct —
#                        the `tokenizers` crate rejects the
#                        onnx-community converted tokenizer format)
#
# Any INT4 ONNX chat export with inputs (input_ids, attention_mask)
# and a `logits` output works — e.g. onnx-community/Qwen2.5-0.5B-Instruct-ONNX
# (set CHRONOS_AI_HF_REPO accordingly, then point Chronos at the files
# with CHRONOS_AI_MODEL / CHRONOS_AI_TOKENIZER if the names differ).
set -euo pipefail

MODEL_DIR="${CHRONOS_AI_DIR:-models}"
HF_REPO="${CHRONOS_AI_HF_REPO:-onnx-community/SmolLM2-135M-Instruct-ONNX}"
ONNX_FILE="${CHRONOS_AI_ONNX_FILE:-onnx/model_quantized.onnx}"
TOKENIZER_REPO="${CHRONOS_AI_TOKENIZER_REPO:-HuggingFaceTB/SmolLM2-135M-Instruct}"
BASE_URL="https://huggingface.co/${HF_REPO}/resolve/main"
TOKENIZER_BASE_URL="https://huggingface.co/${TOKENIZER_REPO}/resolve/main"

command -v curl >/dev/null 2>&1 || {
  echo "error: curl is required but not found in PATH" >&2
  exit 1
}

mkdir -p "${MODEL_DIR}"

download() {
  local base_url="$1" remote="$2" local_file="$3"
  echo "Downloading ${base_url}/${remote} -> ${local_file}"
  curl -fL --retry 3 -o "${local_file}" "${base_url}/${remote}"
}

download "${BASE_URL}" "${ONNX_FILE}" "${MODEL_DIR}/smollm2-135m-int4.onnx"
download "${TOKENIZER_BASE_URL}" "tokenizer.json" "${MODEL_DIR}/smollm2-135m-tokenizer.json"

echo
echo "Done. Files in ${MODEL_DIR}/:"
ls -lh "${MODEL_DIR}/smollm2-135m-int4.onnx" "${MODEL_DIR}/smollm2-135m-tokenizer.json"
echo
echo "Build the commander in (needs a native ONNX Runtime toolchain, e.g. clang):"
echo "  cargo build -p chronos-cli --features ai"
echo
echo "Then, from the directory containing ${MODEL_DIR}/:"
echo '  chronos ask --ai "what is the derivative of x^3 with respect to x?"'
echo "  chronos repl        # and try:  :ai differentiate x^3"
echo
echo "If the default repo layout ever changes and a download 404s, grab any"
echo "compatible INT4 ONNX export + tokenizer.json manually and point Chronos"
echo "at them with CHRONOS_AI_MODEL / CHRONOS_AI_TOKENIZER."
