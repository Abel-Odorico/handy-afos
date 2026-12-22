#!/usr/bin/env bash
# Fork-only (see FORK.md): downloads the model that recognizes people by voice
# into src-tauri/resources/fork/diarization/, where the app bundles it. Run it
# once before `bun run tauri dev` or a build on macOS. The release workflow runs
# it too. The file is ~27 MB and is not kept in git. (The model that separates
# the voices is downloaded by the app itself.)
set -euo pipefail

DEST="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/resources/fork/diarization"
BASE="https://github.com/k2-fsa/sherpa-onnx/releases/download"
mkdir -p "$DEST"

if [ ! -s "$DEST/embedding.onnx" ]; then
  # "recongition" is how the upstream release tag is spelled.
  curl -fsSL --retry 4 -o "$DEST/embedding.onnx" \
    "$BASE/speaker-recongition-models/wespeaker_en_voxceleb_resnet34_LM.onnx"
fi

ls -lh "$DEST"
