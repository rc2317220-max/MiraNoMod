#!/usr/bin/env python3
"""Local-only PrismarineJS data conversion. Never authorizes a game action."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import zipfile

FIELDS = ('items','blocks','biomes','entities','foods','attributes','effects','enchantments','materials','recipes','blockLoot','entityLoot','blockCollisionShapes','language')
LIMIT = 32 * 1024 * 1024

def load(z, path):
    info = z.getinfo(path)
    if info.file_size > LIMIT:
        raise ValueError('oversized JSON: '+path)
    return json.loads(z.read(info))

def convert(archive, version, out):
    with zipfile.ZipFile(archive) as z:
        names = z.namelist()
        if len(names) != len(set(names)) or len(names)>20000:
            raise ValueError('invalid archive directory')
        maps = [p for p in names if p.endswith('/data/dataPaths.json') or p=='data/dataPaths.json']
        if len(maps)!=1:
            raise ValueError('expected one dataPaths.json')
        base = maps[0][:-len('dataPaths.json')]
        paths = load(z,maps[0])['pc']
        if version not in paths:
            raise ValueError('requested Java version unavailable; no silent fallback')
        entries, sources = {}, {}
        for field in (*FIELDS,'version'):
            directory=paths[version].get(field)
            if directory is None: continue
            if not re.fullmatch(r'pc/[A-Za-z0-9_.-]+',directory) or directory.split('/')[-1] in ('.','..'):
                raise ValueError('invalid data path')
            p=base+directory+'/'+field+'.json'
            entries[field]=load(z,p);sources[field]=directory
        if entries['version']['minecraftVersion']!=version:
            raise ValueError('version mismatch')
        ids={}
        for item in entries['items']:
            n, name=item['id'],item['name']
            if type(n)!=int or n in ids or not re.fullmatch(r'[a-z0-9_]+',name):
                raise ValueError('invalid item registry')
            ids[n]='minecraft:'+name
        rows=[]; skipped=0
        for output, variants in sorted(entries['recipes'].items(), key=lambda pair:int(pair[0])):
            for i, r in enumerate(variants):
                result=r.get('result',{}); n=result.get('count'); item=result.get('id')
                if set(result)!={'id','count'} or type(n)!=int or not 1<=n<=64 or type(item)!=int or str(item)!=output or item not in ids or ids[item]=='minecraft:air':
                    skipped+=1;continue
                if set(r)=={'inShape','result'}:
                    shape=r['inShape']
                    if not isinstance(shape,list) or not 1<=len(shape)<=3 or not all(isinstance(row,list) and 1<=len(row)<=3 for row in shape) or len(set(map(len,shape)))!=1:
                        skipped+=1;continue
                    raw=[v for row in shape for v in row if v is not None]
                    station='table' if len(shape)>2 or len(shape[0])>2 else 'hand'
                elif set(r)=={'ingredients','result'} and isinstance(r['ingredients'],list):
                    raw=r['ingredients'];station='table' if len(raw)>4 else 'hand'
                else:
                    skipped+=1;continue
                if not 1<=len(raw)<=9 or any(type(v)!=int or v not in ids or ids[v]=='minecraft:air' for v in raw):
                    skipped+=1;continue
                counts=Counter(ids[v] for v in raw)
                # Synthetic reference ID, explicitly NOT a registry recipe ID.
                rid=f'prismarine:reference/{version}/{output}/{i}'
                rows.append('\t'.join([rid,ids[item],str(n),station,','.join(f'{key}={value}' for key,value in sorted(counts.items()))]))
        if len(rows)>2048:
            raise ValueError('planner recipe limit exceeded')
    digest=hashlib.file_digest(archive.open('rb'),'sha256').hexdigest()
    meta={'authority':'reference_only','declared_java_version':version,'archive_sha256':digest,'sources':sources,'recipe_projections':len(rows),'skipped_recipes':skipped,'synthetic_recipe_ids':True,'counts':{k:len(v) for k,v in entries.items()}}
    out.mkdir(parents=True,exist_ok=True)
    (out/'prismarine-reference.json').write_text(json.dumps({'metadata':meta,'entries':entries},ensure_ascii=False,separators=(',',':')),encoding='utf-8')
    (out/'recipes.tsv').write_text('MIRA-REFERENCE-RECIPES-V1\n'+''.join(r+'\n' for r in rows),encoding='utf-8')
    (out/'manifest.json').write_text(json.dumps(meta,indent=2,sort_keys=True)+'\n',encoding='utf-8')
    return meta

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('archive',type=Path);p.add_argument('--version',required=True);p.add_argument('--out',required=True,type=Path)
    a=p.parse_args();print(json.dumps(convert(a.archive,a.version,a.out),indent=2))
