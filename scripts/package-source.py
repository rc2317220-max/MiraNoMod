#!/usr/bin/env python3
"""Package the current working tree as one deterministic source SMOD.
Run in the real MiraNoMod checkout. Does not compile or claim ARM64 validation.
"""
from pathlib import Path
import hashlib
import subprocess
import sys
import tomllib
import zipfile

root = Path(__file__).resolve().parents[1]
manifest = tomllib.loads((root / "sunrise-mod.toml").read_text(encoding="utf-8"))
cargo = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
version = manifest["version"]
if cargo["package"]["version"] != version:
    raise SystemExit("Manifest versions disagree")
out = root / "dist" / ("Mira-Manus-Preview8-" + version.split("-", 1)[1].replace(".", "") + ".smod")
paths = {p.relative_to(root).as_posix(): p for d in ("src", "assets", "data", "knowledge") for p in (root / d).rglob("*") if p.is_file()}
paths.update({n: root / n for n in ("Cargo.toml", "sunrise-mod.toml", "icon.png")})
for required in ("src/lib.rs", "src/manus.rs", "src/manus_settings.rs", "src/manus_perception.rs", "src/manus_motion.rs"):
    if required not in paths:
        raise SystemExit("Missing required Manus module: " + required)
out.parent.mkdir(parents=True, exist_ok=True)
tmp = out.with_suffix(".smod.tmp")
try:
    with zipfile.ZipFile(tmp, "w", compression=zipfile.ZIP_STORED) as archive:
        for name, p in sorted(paths.items()):
            if p.is_symlink():
                raise SystemExit("Unexpected symlink: " + name)
            info = zipfile.ZipInfo(name, date_time=(1980,1,1,0,0,0))
            info.compress_type = zipfile.ZIP_STORED
            info.external_attr = 0o100644 << 16
            archive.writestr(info, p.read_bytes())
    subprocess.run([sys.executable, str(root / "scripts/verify-source-package.py"), str(tmp)], check=True)
    tmp.replace(out)
finally:
    tmp.unlink(missing_ok=True)
print(out)
print("SOURCE SMOD ONLY; compile and test in Preview 8 before using in an important world.")
