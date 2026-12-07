#!/usr/bin/env python3
"""Import the original R01/R08 assets without overwriting newer V3 source.
Never execute files from the input archive. Produces an auditable report.
"""
import argparse
import hashlib
import json
import re
import stat
import subprocess
import zipfile
from pathlib import Path, PurePosixPath

ROOTS = {"Mira-Mod", "MiraNoMod", "Mira_Mod_R01", "MiraNoMod-arquivos-pendentes"}
MAX_FILE = 32 * 1024 * 1024
MAX_TOTAL = 100 * 1024 * 1024

def digest(data):
    return hashlib.sha256(data).hexdigest()

def safe_name(name):
    if "\\" in name or "\0" in name or name.startswith("/"):
        raise ValueError("unsafe ZIP path")
    parts = name.rstrip("/").split("/")
    if any(not p or p in {".", ".."} or ":" in p or p.startswith(".") for p in parts):
        raise ValueError("unsafe ZIP path: " + name)
    if parts[0] in ROOTS:
        parts = parts[1:]
    return "/".join(parts)

def allowed(name):
    p = PurePosixPath(name)
    # Only project-owned assets and original development sources.
    if name.startswith("assets/mira/"):
        return p.suffix.lower() in {".obj", ".mtl", ".json", ".png", ".ogg"}
    if name.startswith("art/"):
        return p.suffix.lower() in {".blend", ".glb", ".png", ".json", ".md", ".csv", ".py"}
    if name.startswith("tools/"):
        return p.suffix.lower() in {".py", ".json", ".md", ".sh"}
    # Logs are not blindly copied into a public repo.
    return False

def checked_dest(root, name):
    path = root.joinpath(*PurePosixPath(name).parts)
    if not path.resolve().is_relative_to(root):
        raise ValueError("destination escapes root: " + name)
    if any(parent.is_symlink() for parent in [path, *path.parents] if parent != root):
        raise ValueError("destination symlink: " + name)
    return path

def inspect_obj(path, expected):
    vertices = uvs = normals = faces = 0
    for line in path.read_text(encoding="utf-8").splitlines():
        a = line.split()
        if not a or a[0].startswith("#"):
            continue
        if a[0] == "v":
            vertices += 1
        elif a[0] == "vt":
            uvs += 1
        elif a[0] == "vn":
            normals += 1
        elif a[0] == "f":
            if len(a) != 5:
                raise ValueError(f"{path.name}: expected quad")
            for ref in a[1:]:
                idx = ref.split("/")
                if len(idx) < 2 or not idx[1]:
                    raise ValueError(f"{path.name}: missing UV")
                for pos, limit in enumerate((vertices, uvs, normals)):
                    if pos < len(idx) and idx[pos]:
                        k = int(idx[pos])
                        if k == 0 or not (-limit <= k <= limit):
                            raise ValueError(f"{path.name}: invalid OBJ index")
            faces += 1
    if faces != expected:
        raise ValueError(f"{path.name}: {faces} faces, expected {expected}")
    return faces

def main():
    p = argparse.ArgumentParser()
    p.add_argument("archive", type=Path)
    p.add_argument("--root", type=Path, default=Path.cwd())
    p.add_argument("--report", type=Path, required=True)
    p.add_argument("--sha256", default="")
    p.add_argument("--stage", action="store_true")
    a = p.parse_args()
    root = a.root.resolve()
    if not (root / "src/mesh_generated.rs").is_file():
        raise SystemExit("root does not contain Mira source")
    if a.archive.stat().st_size > MAX_FILE:
        raise SystemExit("archive too large")
    archive_sha = digest(a.archive.read_bytes())
    if a.sha256 and archive_sha.lower() != a.sha256.lower():
        raise SystemExit("archive SHA256 mismatch")
    report = {"archive_sha256": archive_sha, "added": [], "identical": [],
              "conflicts": [], "skipped": [], "validation": {}, "errors": []}
    pending = {}
    seen = set()
    with zipfile.ZipFile(a.archive) as z:
        infos = z.infolist()
        if len(infos) > 1024 or sum(i.file_size for i in infos) > MAX_TOTAL:
            raise SystemExit("archive exceeds limits")
        for i in infos:
            if i.file_size > MAX_FILE or i.flag_bits & 1:
                raise SystemExit("archive member refused")
            mode = i.external_attr >> 16
            if stat.S_ISLNK(mode) or (stat.S_IFMT(mode) not in (0, stat.S_IFREG, stat.S_IFDIR)):
                raise SystemExit("archive special file refused")
            name = safe_name(i.filename)
            if i.is_dir():
                continue
            if not name or name in seen:
                raise SystemExit("duplicate/empty archive path")
            seen.add(name)
            if not allowed(name):
                report["skipped"].append(name)
                continue
            dest = checked_dest(root, name)
            data = z.read(i)
            entry = {"path": name, "bytes": len(data), "sha256": digest(data)}
            if dest.exists():
                if not dest.is_file():
                    raise SystemExit("destination not a regular file")
                if dest.read_bytes() == data:
                    report["identical"].append(entry)
                else:
                    report["conflicts"].append(entry)
            else:
                pending[name] = data
                report["added"].append(entry)
    # Exclusive creation; no silent overwrite or execution of imported scripts.
    for name, data in pending.items():
        dest = checked_dest(root, name)
        dest.parent.mkdir(parents=True, exist_ok=True)
        with dest.open("xb") as f:
            f.write(data)
    # Runtime asset IDs must match the checked-in source, not an invented mesh.
    groups = re.findall(r'id:\s*"mira:entity/(part_\d+_[01])".*?count:\s*(\d+)', 
                       (root / "src/mesh_generated.rs").read_text(encoding="utf-8"))
    if len(groups) != 17 or sum(int(n) for _, n in groups) != 4498:
        report["errors"].append("unexpected R08 groups/face count in source")
    for name, count in groups:
        path = root / f"assets/mira/models/entity/{name}.obj"
        try:
            report["validation"][name] = inspect_obj(path, int(count))
        except (OSError, ValueError, UnicodeError) as e:
            report["errors"].append(f"{name}: {e}")
    atlas = root / "assets/mira/textures/block/mira_atlas.png"
    if not atlas.is_file() or not atlas.read_bytes().startswith(b"\x89PNG\r\n\x1a\n"):
        report["errors"].append("missing/invalid runtime atlas")
    art = root / "art"
    if not any(x.is_file() for x in art.rglob("*.blend")):
        report["errors"].append("editable Blender source missing")
    if not any(x.is_file() and x.read_bytes()[:4] == b"glTF" for x in art.rglob("*.glb")):
        report["errors"].append("GLB source missing/invalid")
    if not any(x.is_file() and x.read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
               for x in art.rglob("*emissive*.png")):
        report["errors"].append("emissive source texture missing/invalid")
    if any(x["path"].startswith("assets/mira/") for x in report["conflicts"]):
        report["errors"].append("runtime conflicts require explicit review")
    a.report.parent.mkdir(parents=True, exist_ok=True)
    a.report.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"added={len(report['added'])}, conflicts={len(report['conflicts'])}, errors={len(report['errors'])}")
    if report["errors"]:
        raise SystemExit("R08 import not accepted; inspect JSON report")
    if a.stage and pending:
        subprocess.run(["git", "-C", str(root), "add", "--", *sorted(pending)], check=True)

if __name__ == "__main__":
    main()
