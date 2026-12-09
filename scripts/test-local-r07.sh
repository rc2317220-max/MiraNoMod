#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
compiler="${RUSTC:-rustc}"
source config/versions.env
if [[ $("$compiler" -Vv | sed -n 's/^commit-hash: //p') != "$RUST_REVISION" ]]; then
    if [[ ${MIRA_STRICT_TOOLCHAIN:-0} == 1 ]]; then echo "rustc is not $RUST_VERSION ($RUST_REVISION)"; exit 1; fi
    echo "warning: rustc differs from pinned $RUST_VERSION; results are host-logic evidence only" >&2
fi
out="${1:-evidence/r07}"
mkdir -p "$out"
"$compiler" -Vv > "$out/toolchain.txt"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
failed=0
for name in brain experience knowledge_tests slot_knowledge dynamic_craft_tests strategy engineering identity survival_tests handover_contract pending dialogue_tests resources spatial landmarks navigation routine metabolism animation voice semantics; do
    if ! "$compiler" --edition=2024 --test "src/$name.rs" -o "$tmp/$name" > "$out/$name.log" 2>&1; then
        echo "$name: compile failed"; tail -n 30 "$out/$name.log"; failed=1; continue
    fi
    "$tmp/$name" >> "$out/$name.log" 2>&1 || failed=1
    grep -E 'test result:|FAILED' "$out/$name.log"
done
if grep -nE 'fn[[:space:]]+register_commands|Command::new[[:space:]]*\(' src/*.rs; then
    echo "Legacy game command registration found"; exit 1
fi
if [[ ${MIRA_HOST_VOICE_LAB:-0} == 1 ]]; then
    "$tmp/voice" --ignored > "$out/voice-host-test.log" 2>&1
    "$compiler" --cfg mira_host_voice --edition=2024 -O tools/voice_lab.rs -o "$tmp/voice_lab"
    "$tmp/voice_lab" "$out/voice-lab" > "$out/voice-lab-run.log"
fi
[[ $failed == 0 ]] || { echo "Core tests failed"; exit 1; }
echo "Core + optional host-only synthesis; not an ARM64 or Sunrise runtime test."
