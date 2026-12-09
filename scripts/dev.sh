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
 check|build) task="$1"; shift; exec cargo sunrise-mod "$task" "$@" ;;
 *) echo 'Usage: bash scripts/dev.sh {status|core|check|build}' >&2; exit 2 ;;
esac
