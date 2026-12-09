#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
compiler="${RUSTC:-rustc}"
source config/versions.env
[[ $("$compiler" -Vv | sed -n 's/^commit-hash: //p') == "$RUST_REVISION" ]]
out="${1:-evidence/r07}"
mkdir -p "$out"
"$compiler" -Vv > "$out/toolchain.txt"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for name in brain engineering identity survival_tests handover_contract pending dialogue_tests resources spatial landmarks navigation routine metabolism animation voice; do
    extra=()
    if [[ "$name" == dialogue_tests ]]; then extra=(--cfg mira_legacy_sdk_check); fi
    "$compiler" "${extra[@]}" --edition=2024 --test "src/$name.rs" -o "$tmp/$name" > "$out/$name.log" 2>&1
    "$tmp/$name" >> "$out/$name.log" 2>&1
    grep 'test result:' "$out/$name.log"
done
if grep -nE 'fn[[:space:]]+register_commands|Command::new[[:space:]]*\(' src/*.rs; then
    echo "Legacy game command registration found"; exit 1
fi
if [[ ${MIRA_HOST_VOICE_LAB:-0} == 1 ]]; then
    "$tmp/voice" --ignored > "$out/voice-host-test.log" 2>&1
    "$compiler" --cfg mira_host_voice --edition=2024 -O tools/voice_lab.rs -o "$tmp/voice_lab"
    "$tmp/voice_lab" "$out/voice-lab" > "$out/voice-lab-run.log"
fi
echo "Core + optional host-only synthesis; not an ARM64 or Sunrise runtime test."
