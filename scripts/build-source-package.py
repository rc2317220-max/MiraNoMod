#!/usr/bin/env python3
"""Generate a deterministic, source-only SMOD from the actual runtime tree."""
from pathlib import Path
import argparse, tomllib, zipfile, hashlib
root = Path(__file__).resolve().parents[1]
manifest = tomllib.loads((root / "sunrise-mod.toml").read_text(encoding="utf-8"))
cargo = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
version = manifest["version"]
if cargo["package"]["version"] != version:
    raise SystemExit("Manifest versions disagree")
p = argparse.ArgumentParser()
p.add_argument("--output", type=Path)
args = p.parse_args()
out = args.output or root / "dist" / ("Mira-ElevenLabs-Preview8-" + version.split("-", 1)[1].replace(".", "") + ".smod")
files = {f.relative_to(root).as_posix(): f for d in ("src","assets","data","knowledge") for f in (root / d).rglob("*") if f.is_file()}
files.update({n: root / n for n in ("Cargo.toml","sunrise-mod.toml","icon.png")})
out.parent.mkdir(parents=True, exist_ok=True)
with zipfile.ZipFile(out, "w", compression=zipfile.ZIP_STORED) as z:
    for name, file in sorted(files.items()):
        if file.is_symlink():
            raise SystemExit("Symlink in runtime: " + name)
        info = zipfile.ZipInfo(name, date_time=(1980,1,1,0,0,0))
        info.compress_type = zipfile.ZIP_STORED
        z.writestr(info, file.read_bytes())
with zipfile.ZipFile(out) as z:
    assert z.testzip() is None and set(z.namelist()) == set(files)
    for name, file in files.items():
        assert z.read(name) == file.read_bytes(), name
print(out, len(files), out.stat().st_size, hashlib.sha256(out.read_bytes()).hexdigest())
