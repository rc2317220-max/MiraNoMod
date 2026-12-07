#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
out="${1:-evidence/local-core}"
mkdir -p "$out"
exec > >(tee "$out/core-tests.log") 2>&1
git rev-parse HEAD
MIRA_HOST_VOICE_LAB=0 bash scripts/test-local-r07.sh "$out"
