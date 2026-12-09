#!/usr/bin/env python3
"""Build a local, reference-only knowledge pack from an installed Java game JAR
or one ZIP of generated vanilla data. No extraction, downloads, or code execution.
Unsupported recipe formats remain in the reference JSON, never executable plans.
"""
import argparse
import collections
import hashlib
import json
from pathlib import Path
import re
import zipfile

MAX_MEMBER = 2 * 1024 * 1024
MAX_TOTAL = 64 * 1024 * 1024
MAX_FILES = 20000
RESOURCE = re.compile(r"[a-z0-9_.-]+:[a-z0-9_./-]+\Z")
DATA = re.compile(r"data/([a-z0-9_.-]+)/(recipe|recipes|loot_table|loot_tables|tags/item|tags/block|tags/items|tags/blocks|worldgen/biome)/([a-z0-9_./-]+)\.json\Z")
LANG = re.compile(r"assets/([a-z0-9_.-]+)/lang/(pt_br|en_us)\.json\Z")

def identifier(s):
    if not isinstance(s, str):
        return None
    s = s if ":" in s else "minecraft:" + s
    return s if len(s) <= 160 and RESOURCE.fullmatch(s) and all(x not in ("", ".", "..") for x in s.split(":", 1)[1].split("/")) else None

def exact_ingredient(v):
    if isinstance(v, dict) and set(v) == {"item"}:
        v = v["item"]
    return identifier(v)

def recipe_row(rid, r):
    if not isinstance(r, dict):
        return None
    typ = r.get("type")
    if typ not in ("minecraft:crafting_shaped", "minecraft:crafting_shapeless"):
        return None
    result = r.get("result")
    if not isinstance(result, dict) or set(result) - {"id", "item", "count"} or ("id" in result and "item" in result):
        return None
    output = identifier(result.get("id", result.get("item")))
    count = result.get("count", 1)
    if not output or type(count) is not int or not 1 <= count <= 64:
        return None
    if typ.endswith("shaped") and not typ.endswith("shapeless"):
        pattern, key = r.get("pattern"), r.get("key")
        if not isinstance(pattern, list) or not 1 <= len(pattern) <= 3 or not isinstance(key, dict):
            return None
        if not all(isinstance(x, str) and 1 <= len(x) <= 3 for x in pattern) or len(set(map(len, pattern))) != 1:
            return None
        symbols = [s for row in pattern for s in row if s != " "]
        if set(symbols) != set(key) or not symbols:
            return None
        ingredients = [key[s] for s in symbols]
        station = "table" if len(pattern) > 2 or len(pattern[0]) > 2 else "hand"
    else:
        ingredients = r.get("ingredients")
        if not isinstance(ingredients, list) or not 1 <= len(ingredients) <= 9:
            return None
        station = "table" if len(ingredients) > 4 else "hand"
    items = [exact_ingredient(i) for i in ingredients]
    if any(i is None or i == "minecraft:air" for i in items):
        return None
    # Counts are a lower-information advisory projection. Grid, components,
    # remainders and actual recipe matching must be checked by the engine.
    return "\t".join([rid, output, str(count), station, ",".join(f"{i}={n}" for i, n in sorted(collections.Counter(items).items()))])

def unique_json_pairs(pairs):
    out = {}
    for key, value in pairs:
        if key in out:
            raise ValueError("duplicate JSON key")
        out[key] = value
    return out

def collect(source, version):
    entries, rows, seen = {}, [], set()
    total = 0
    with zipfile.ZipFile(source) as z:
        if len(z.infolist()) > 250000:
            raise ValueError("archive entry limit exceeded")
        for info in z.infolist():
            path = info.filename
            match = DATA.fullmatch(path)
            lang = LANG.fullmatch(path)
            if not match and not lang:
                continue
            if path in seen or info.file_size > MAX_MEMBER:
                raise ValueError("duplicate or oversized knowledge member: " + path)
            seen.add(path)
            total += info.file_size
            if len(seen) > MAX_FILES or total > MAX_TOTAL:
                raise ValueError("knowledge budget exceeded")
            with z.open(info) as stream:
                raw = stream.read(MAX_MEMBER + 1)
            if len(raw) != info.file_size:
                raise ValueError("unexpected member length")
            obj = json.loads(raw, object_pairs_hook=unique_json_pairs)
            entries[path] = obj
            if match and match[2] in ("recipe", "recipes"):
                rid = identifier(match[1] + ":" + match[3])
                row = recipe_row(rid, obj) if rid else None
                if row:
                    rows.append(row)
    if not entries:
        raise ValueError("no supported data found; use inner game JAR, not launcher/bundler")
    rows.sort()
    if len({r.split("\t")[0] for r in rows}) != len(rows):
        raise ValueError("duplicate recipe IDs across formats")
    digest = hashlib.sha256()
    with open(source, "rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return {"format": "mira-reference-v1", "declared_version": version, "archive_sha256": digest.hexdigest(), "authority": "local_reference_only", "entries": entries}, rows

def main():
    p = argparse.ArgumentParser()
    p.add_argument("archive", type=Path)
    p.add_argument("--version", required=True)
    p.add_argument("--out", type=Path, required=True)
    args = p.parse_args()
    pack, rows = collect(args.archive, args.version)
    args.out.mkdir(parents=True, exist_ok=True)
    (args.out / "reference.json").write_text(json.dumps(pack, ensure_ascii=False, sort_keys=True, separators=(",", ":")), encoding="utf-8")
    (args.out / "recipes.tsv").write_text("MIRA-REFERENCE-RECIPES-V1\n" + "".join(r + "\n" for r in rows), encoding="utf-8")
    print(f"{len(pack['entries'])} reference entries, {len(rows)} exact ingredient projections (not executable)")

if __name__ == "__main__":
    main()
