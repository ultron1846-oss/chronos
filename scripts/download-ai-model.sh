#!/usr/bin/env bash
# Download the local AI model (commander + built-in LLM brain) for Chronos.
#
# The commander is an *existing* small instruct model run locally via
# ONNX — Qwen2.5-1.5B-Instruct (INT4, ~1GB) by default. Chronos asks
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
#                        onnx-community Qwen2.5-1.5B-Instruct ONNX mirror)
#   CHRONOS_AI_ONNX_FILE path of the .onnx in that repo
#                        (default: auto-detected — model_quantized.onnx /
#                        model_q4.onnx / model.onnx, first that exists)
#   CHRONOS_AI_TOKENIZER_REPO repo to fetch tokenizer.json from
#                        (default: Qwen/Qwen2.5-1.5B-Instruct —
#                        the `tokenizers` crate rejects the
#                        onnx-community converted tokenizer format)
#
# Any INT4 ONNX chat export with inputs (input_ids, attention_mask)
# and a `logits` output works — e.g. onnx-community/SmolLM2-135M-Instruct-ONNX
# (~80MB; much faster, much weaker) or Qwen2.5-3B-Instruct for more quality
# (set CHRONOS_AI_HF_REPO accordingly, then point Chronos at the files
# with CHRONOS_AI_MODEL / CHRONOS_AI_TOKENIZER if the names differ).
set -euo pipefail

MODEL_DIR="${CHRONOS_AI_DIR:-models}"
HF_REPO="${CHRONOS_AI_HF_REPO:-onnx-community/Qwen2.5-1.5B-Instruct-ONNX}"
ONNX_FILE="${CHRONOS_AI_ONNX_FILE:-}"
TOKENIZER_REPO="${CHRONOS_AI_TOKENIZER_REPO:-Qwen/Qwen2.5-1.5B-Instruct}"
BASE_URL="https://huggingface.co/${HF_REPO}/resolve/main"
TOKENIZER_BASE_URL="https://huggingface.co/${TOKENIZER_REPO}/resolve/main"

# The default repo's quantized weights may be named model_quantized.onnx
# or model_q4.onnx depending on the export; probe for the first that exists.
if [ -z "${ONNX_FILE}" ]; then
  for candidate in onnx/model_quantized.onnx onnx/model_q4.onnx onnx/model.onnx; do
    if curl -fsIL "${BASE_URL}/${candidate}" >/dev/null 2>&1; then
      ONNX_FILE="${candidate}"
      break
    fi
  done
  ONNX_FILE="${ONNX_FILE:-onnx/model_quantized.onnx}"
fi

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

download "${BASE_URL}" "${ONNX_FILE}" "${MODEL_DIR}/qwen2.5-1.5b-int4.onnx"
download "${TOKENIZER_BASE_URL}" "tokenizer.json" "${MODEL_DIR}/qwen2.5-1.5b-tokenizer.json"

echo
echo "Done. Files in ${MODEL_DIR}/:"
ls -lh "${MODEL_DIR}/qwen2.5-1.5b-int4.onnx" "${MODEL_DIR}/qwen2.5-1.5b-tokenizer.json"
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
