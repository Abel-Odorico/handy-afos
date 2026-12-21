#!/usr/bin/env bash
# Fork-only (see FORK.md): downloads the two models that the Participants tab
# uses to separate voices, into src-tauri/resources/fork/diarization/, where
# the app bundles them. Run it once before `bun run tauri dev` or a build on
# macOS. The release workflow runs it too. The files are ~33 MB and are not
# kept in git.
set -euo pipefail

DEST="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/resources/fork/diarization"
BASE="https://github.com/k2-fsa/sherpa-onnx/releases/download"
mkdir -p "$DEST"

if [ ! -s "$DEST/segmentation.onnx" ]; then
  TMP="$(mktemp -d)"
  curl -fsSL --retry 4 -o "$TMP/seg.tar.bz2" \
    "$BASE/speaker-segmentation-models/sherpa-onnx-pyannote-segmentation-3-0.tar.bz2"
  tar -xjf "$TMP/seg.tar.bz2" -C "$TMP"
  mv "$TMP/sherpa-onnx-pyannote-segmentation-3-0/model.onnx" "$DEST/segmentation.onnx"
  rm -rf "$TMP"
fi

if [ ! -s "$DEST/embedding.onnx" ]; then
  # "recongition" is how the upstream release tag is spelled.
  curl -fsSL --retry 4 -o "$DEST/embedding.onnx" \
    "$BASE/speaker-recongition-models/wespeaker_en_voxceleb_resnet34_LM.onnx"
fi

ls -lh "$DEST"
