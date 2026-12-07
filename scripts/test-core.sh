#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source config/versions.env
out="${1:-evidence/local-core}"
mkdir -p "$out"
exec > >(tee "$out/core-tests.log") 2>&1
git rev-parse HEAD
compiler="${RUSTC:-rustc}"
"$compiler" -Vv
actual=$("$compiler" -Vv | sed -n 's/^commit-hash: //p')
test "$actual" = "$RUST_REVISION" || { echo "Rust revision mismatch"; exit 1; }
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
"$compiler" --edition=2024 --test src/brain.rs -o "$tmp/brain"
"$tmp/brain"
"$compiler" --edition=2024 --test src/dialogue_tests.rs -o "$tmp/dialogue"
"$compiler" --edition=2024 --test src/identity.rs -o "$tmp/identity"
"$tmp/identity"
"$compiler" --edition=2024 --test src/resources.rs -o "$tmp/resources"
"$tmp/resources"
for name in survival handover_contract pending spatial navigation; do
    "$compiler" --edition=2024 --test "src/$name.rs" -o "$tmp/$name"
    "$tmp/$name"
done
if grep -nE 'fn[[:space:]]+register_commands|Command::new[[:space:]]*\(' src/*.rs; then
    echo "Legacy command registration found"
    exit 1
fi
echo "Core-only tests; not a Sunrise ABI/build/in-game validation."
