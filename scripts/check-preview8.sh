#!/usr/bin/env bash
# Source-level check against the pinned Preview 8 API, not a signed SDK/ARM64 build.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root"
source config/versions.env
out=$(realpath -m "${1:-evidence/local-preview8}")
mkdir -p "$out"
exec > >(tee "$out/setup.log") 2>&1
git rev-parse HEAD > "$out/source-commit.txt"
rustc -vV | tee "$out/rustc.txt"
grep -Fx "commit-hash: $RUST_REVISION" "$out/rustc.txt"
grep -Fx "release: $RUST_VERSION" "$out/rustc.txt"
cargo -V
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
engine="$tmp/engine"
git init -q "$engine"
git -C "$engine" remote add origin https://github.com/starling-client/starling.git
git -C "$engine" fetch --no-tags --depth=1 origin "$ENGINE_COMMIT"
git -C "$engine" checkout --detach FETCH_HEAD
test "$(git -C "$engine" rev-parse HEAD)" = "$ENGINE_COMMIT"
git -C "$engine" submodule update --init --recursive --depth 1
git -C "$engine" rev-parse HEAD > "$out/engine-commit.txt"
check="$tmp/check"
mkdir "$check"
ln -s "$root/src" "$check/src"
# Derive a temporary manifest from the actual shipped one. Never alter the
# package manifest, remove a dependency or switch to a legacy API.
python3 - "$root/Cargo.toml" "$engine" "$check/Cargo.toml" <<'PY'
import json, pathlib, sys, tomllib
source, engine, dest = map(pathlib.Path, sys.argv[1:])
raw = source.read_text(encoding="utf-8")
old = '".sunrise/sdk/api/crates/sunrise-mod-api"'
if raw.count(old) != 1:
    raise SystemExit("Unexpected SDK path in shipped Cargo.toml")
api = engine / "crates/sunrise-mod-api"
if not (api / "Cargo.toml").is_file():
    raise SystemExit("Missing pinned mod API")
raw = raw.replace(old, json.dumps(str(api)))
patches = tomllib.loads((engine / "Cargo.toml").read_text(encoding="utf-8")).get("patch", {}).get("crates-io", {})
if patches:
    raw += "\n[patch.crates-io]\n"
    for name, spec in patches.items():
        if not isinstance(spec, dict) or set(spec) != {"path"}:
            raise SystemExit("Unsupported upstream patch: " + name)
        path = engine / spec["path"]
        if not (path / "Cargo.toml").is_file():
            raise SystemExit("Missing upstream patch: " + name)
        raw += f"{name} = {{ path = {json.dumps(str(path))} }}\n"
tomllib.loads(raw)
dest.write_text(raw, encoding="utf-8")
PY
cp "$check/Cargo.toml" "$out/check-Cargo.toml"
# Seed resolution with the engine lock; the independent mod adds its own
# package, so Cargo must be allowed to reconcile the lock on the first pass.
cp "$engine/Cargo.lock" "$check/Cargo.lock"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_NET_RETRY=3
set +e
cargo check --manifest-path "$check/Cargo.toml" --lib --tests --message-format=human 2>&1 | tee "$out/cargo-check.log"
status=${PIPESTATUS[0]}
set -e
cp "$check/Cargo.lock" "$out/check-Cargo.lock"
printf '%s\n' "$status" > "$out/exit-code.txt"
exit "$status"
