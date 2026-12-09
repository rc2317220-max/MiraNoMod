#!/usr/bin/env python3
"""Verify the current source SMOD against the tracked runtime tree."""
from pathlib import Path
import hashlib
import sys
import tomllib
import zipfile

root = Path(__file__).resolve().parents[1]
manifest = tomllib.loads((root / "sunrise-mod.toml").read_text(encoding="utf-8"))
cargo = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
version = manifest["version"]
if cargo["package"]["version"] != version:
    raise SystemExit("Manifest versions disagree")
default = root / "dist" / ("Mira-ElevenLabs-Preview8-" + version.split("-", 1)[1].replace(".", "") + ".smod")
package = Path(sys.argv[1]) if len(sys.argv) == 2 else default
if len(sys.argv) > 2:
    raise SystemExit("usage: verify-source-package.py [SMOD]")
paths = {p.relative_to(root).as_posix(): p for directory in ("src", "assets", "data", "knowledge") for p in (root / directory).rglob("*") if p.is_file()}
paths.update({name: root / name for name in ("Cargo.toml", "sunrise-mod.toml", "icon.png")})
with zipfile.ZipFile(package) as archive:
    entries = archive.infolist()
    names = [item.filename for item in entries]
    if len(set(names)) != len(names) or set(names) != set(paths):
        raise SystemExit("Missing, duplicate or unexpected runtime entries")
    if archive.testzip() is not None:
        raise SystemExit("ZIP CRC verification failed")
    for item in entries:
        if item.compress_type != zipfile.ZIP_STORED or item.flag_bits & 1:
            raise SystemExit("Unsupported package entry: " + item.filename)
        if archive.read(item) != paths[item.filename].read_bytes():
            raise SystemExit("Source/package mismatch: " + item.filename)
print(f"{version}: {len(paths)} exact runtime entries; {package.stat().st_size} bytes")
print("SHA256", hashlib.sha256(package.read_bytes()).hexdigest())
