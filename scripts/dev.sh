#!/usr/bin/env bash
# Optional shortcuts. Run directly in the current project; never duplicate it.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
source config/versions.env
case "${1:-status}" in
 status)
    printf 'MiraNoMod: %s\nEngine: %s\nMinecraft: %s\nExpected Rust: %s\n' "$(git rev-parse --short HEAD 2>/dev/null || echo unknown)" "$ENGINE_COMMIT" "$MINECRAFT_VERSION" "$RUST_VERSION"
    for tool in rustc cargo cargo-sunrise-mod python3 git; do
      if command -v "$tool" >/dev/null; then printf '%s: %s\n' "$tool" "$(command -v "$tool")"; else printf '%s: unavailable\n' "$tool"; fi
    done
    if command -v rustc >/dev/null; then rustc -Vv; fi
    for path in .sunrise/sdk/api/crates/sunrise-mod-api .sunrise/sdk/sdk.json Cargo.lock knowledge-local/mc26-recipes.tsv knowledge-local/mc26-names.tsv; do
      if [[ -e "$path" ]]; then printf '%s: present\n' "$path"; else printf '%s: missing\n' "$path"; fi
    done
    printf 'NDK: %s\n' "${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-not configured}}"
    ;;
 core) shift; exec bash scripts/test-core.sh "$@" ;;
 apicheck)
    # Type-check against the exact pinned engine source when the signed SDK is not available.
    # Uses .work/ for the dependency (never a copy of this mod) and links the path the SDK uses.
    shift
    src=".work/starling-$ENGINE_COMMIT"
    if [[ ! -d "$src/crates/sunrise-mod-api" ]]; then
      mkdir -p .work
      curl -fsSL -o ".work/starling-$ENGINE_COMMIT.zip" "https://codeload.github.com/starling-client/starling/zip/$ENGINE_COMMIT"
      (cd .work && unzip -q "starling-$ENGINE_COMMIT.zip" && rm "starling-$ENGINE_COMMIT.zip")
    fi
    if [[ -e .sunrise/sdk/build && ! -L .sunrise/sdk/api ]]; then
      echo "Signed SDK present in .sunrise/sdk; use: bash scripts/dev.sh check" >&2
    else
      mkdir -p .sunrise/sdk && ln -sfn "$PWD/$src" .sunrise/sdk/api
    fi
    cargo check "$@"
    cargo check --no-default-features "$@"
    ;;
 unit)
    # Whole-crate host unit tests (all modules, including ElevenLabs request shaping).
    # Needs the API path from `apicheck` or the signed SDK. Host evidence only, not ARM64 runtime.
    shift; exec cargo test --lib "$@" ;;
 check|build) task="$1"; shift; exec cargo sunrise-mod "$task" "$@" ;;
 *) echo 'Usage: bash scripts/dev.sh {status|core|apicheck|unit|check|build}' >&2; exit 2 ;;
esac
