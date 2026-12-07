#!/usr/bin/env python3
"""Verifica o ZIP da engine por hash antes de preparar SDK; não autentica o SDK binário."""
import argparse, hashlib
from pathlib import Path
p=argparse.ArgumentParser()
p.add_argument("engine_zip",type=Path)
a=p.parse_args()
pins=dict(line.split("=",1) for line in (Path(__file__).resolve().parents[1]/"config/versions.env").read_text().splitlines() if "=" in line)
with a.engine_zip.open("rb") as f:
    sha=hashlib.file_digest(f,"sha256").hexdigest()
print(sha)
if sha != pins["ENGINE_SOURCE_ZIP_SHA256"]:
    raise SystemExit("ERRO: ZIP não corresponde ao pin")
print("ZIP corresponde ao hash fixado; ainda é necessário autenticar o SDK/APK.")
