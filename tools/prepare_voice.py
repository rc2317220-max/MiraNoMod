#!/usr/bin/env python3
"""Explicit setup/check of the local Mira voice. No runtime network."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import tempfile
import urllib.request

FILES = {
    "kokoro-v1_0.pth": (340_000_000, "496dba118d1a58f5f3db2efc88dbdc216e0483fc89fe6e47ee1f2c53f18ad1e4"),
    "voices/pf_dora.pt": (1_048_576, "07e4ff987c5d5a8c3995efd15cc4f0db7c4c15e881b198d8ab7f67ecf51f5eb7"),
}
BASE = "https://huggingface.co/hexgrad/Kokoro-82M/resolve/main/"

def digest_copy(src, dst, cap):
    sha = hashlib.sha256()
    n = 0
    while True:
        data = src.read(1024 * 1024)
        if not data:
            break
        n += len(data)
        if n > cap:
            raise ValueError("asset exceeds allowed size")
        sha.update(data)
        if dst is not None:
            dst.write(data)
    if n == 0:
        raise ValueError("empty asset")
    return sha.hexdigest()

def verify(path, cap, expected):
    with path.open("rb") as src:
        if digest_copy(src, None, cap) != expected:
            raise ValueError(f"SHA-256 mismatch: {path}")

def install(target, source, download):
    target.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".mira-stage-", dir=target) as tmp:
        stage = Path(tmp)
        for name, (cap, expected) in FILES.items():
            dest = target / name
            if dest.is_file():
                try:
                    verify(dest, cap, expected)
                    continue
                except ValueError:
                    pass
            out = stage / name
            out.parent.mkdir(parents=True, exist_ok=True)
            if download:
                src = urllib.request.urlopen(BASE + name, timeout=60)
            else:
                src = (source / name).open("rb")
            with src, out.open("wb") as dst:
                actual = digest_copy(src, dst, cap)
                if actual != expected:
                    raise ValueError(f"SHA-256 mismatch: {name}")
                dst.flush()
                os.fsync(dst.fileno())
        # No replacement until both verified assets have been staged.
        for name in FILES:
            out = stage / name
            if out.exists():
                dest = target / name
                dest.parent.mkdir(parents=True, exist_ok=True)
                os.replace(out, dest)
    for name, (cap, expected) in FILES.items():
        verify(target / name, cap, expected)

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--instance", required=True, type=Path, help="Starling instance root, containing config/")
    modes = p.add_mutually_exclusive_group(required=True)
    modes.add_argument("--check", action="store_true", help="verify installed assets offline")
    modes.add_argument("--source-dir", type=Path, help="copy files from local official-model directory")
    modes.add_argument("--download", action="store_true", help="explicit one-time model download")
    args = p.parse_args()
    if not args.instance.is_dir():
        p.error("instance directory does not exist")
    target = args.instance / "config/mira/voice/kokoro"
    try:
        if args.check:
            for name, (cap, expected) in FILES.items():
                verify(target / name, cap, expected)
        else:
            install(target, args.source_dir, args.download)
    except (OSError, ValueError) as exc:
        p.exit(1, f"Voice setup failed: {exc}\n")
    print(f"Verified local voice assets: {target}")

if __name__ == "__main__":
    main()
