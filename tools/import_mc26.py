#!/usr/bin/env python3
"""Import explicit local mc26-data and optional MineDojo Wiki sample; reference only."""
import argparse, collections, hashlib, json, re, zipfile
from pathlib import Path

MAX = 32 * 1024 * 1024

def read(z, path):
    info = z.getinfo(path)
    if info.file_size > MAX:
        raise ValueError('oversized member: '+path)
    return json.loads(z.read(info))

def digest(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()

def write(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, separators=(',', ':'), sort_keys=True), encoding='utf-8')

def import_data(path, out):
    with zipfile.ZipFile(path) as z:
        names = z.namelist()
        if len(names) > 20000 or len(names) != len(set(names)):
            raise ValueError('invalid archive directory')
        metas = [n for n in names if n.endswith('/_meta.json') or n=='_meta.json']
        if len(metas)!=1: raise ValueError('expected one version metadata')
        root=metas[0][:-len('_meta.json')]
        meta=read(z,metas[0]); version=read(z,root+'version.json')
        if meta.get('id')!='26.3' or version.get('id')!='26.3' or meta.get('world_version')!=version.get('world_version') or meta.get('protocol_version')!=version.get('protocol_version'):
            raise ValueError('version mismatch')
        keys=('items','blocks','block_behaviour','block_properties','entities','block_entities','biomes','registries','components')
        entries={k:read(z,root+k+'.json') for k in keys}
        lang=read(z,root+'lang/pt_br.json')
        prefix=root+'data/minecraft/'
        data={n[len(prefix):]:read(z,n) for n in names if n.startswith(prefix) and n.endswith('.json')}
        items=entries['items']
        tags={ 'minecraft:'+k[len('tags/item/'):-5]:v for k,v in data.items() if k.startswith('tags/item/') }
        memo={}
        def resolve_tag(key, chain=()):
            if key in memo: return memo[key]
            if key in chain or len(chain)>=32 or key not in tags: raise ValueError('unresolved tag '+key)
            result=set()
            for v in tags[key]['values']:
                if not isinstance(v,str): raise ValueError('unsupported tag entry')
                result.update(resolve(v,chain+(key,)))
                if len(result)>4096: raise ValueError('tag expansion limit')
            memo[key]=tuple(sorted(result));return memo[key]
        def resolve(v, chain=()):
            if isinstance(v,list):
                if not 1<=len(v)<=256 or not all(isinstance(x,str) for x in v): raise ValueError('unsupported ingredient alternatives')
                result=tuple(sorted({i for x in v for i in resolve(x,chain)}))
                if not 1<=len(result)<=4096: raise ValueError('invalid alternative count')
                return result
            if not isinstance(v,str): raise ValueError('unsupported ingredient')
            if v.startswith('#'):
                result=resolve_tag(v[1:],chain)
                if not result: raise ValueError('empty ingredient tag')
                return result
            if v not in items or v=='minecraft:air': raise ValueError('unknown ingredient '+v)
            return (v,)
        recipes={}; rejected=collections.Counter(); types=collections.Counter()
        for k,r in sorted(data.items()):
            if not k.startswith('recipe/'): continue
            kind=r.get('type','unknown'); types[kind]+=1
            if kind not in ('minecraft:crafting_shaped','minecraft:crafting_shapeless'): continue
            rid='minecraft:'+k[len('recipe/'):-5]
            try:
                result=r['result']; n=result.get('count',1); item=result['id']
                if set(result)-{'id','count'} or type(n)!=int or not 1<=n<=64 or item not in items or item=='minecraft:air': raise ValueError('unsupported result')
                if kind.endswith('_shaped'):
                    pattern=r['pattern']; key=r['key']
                    if not 1<=len(pattern)<=3 or not all(isinstance(row,str) and 1<=len(row)<=3 for row in pattern) or len(set(map(len,pattern)))!=1: raise ValueError('invalid shape')
                    if set(''.join(pattern))-{' '}!=set(key): raise ValueError('invalid keys')
                    w,h=len(pattern[0]),len(pattern); cells=[[] if v==' ' else list(resolve(key[v])) for row in pattern for v in row]
                    station='table' if w>2 or h>2 else 'hand'
                else:
                    w=h=0; cells=[list(resolve(v)) for v in r['ingredients']]; station='table' if len(cells)>4 else 'hand'
                    if not 1<=len(cells)<=9: raise ValueError('invalid slots')
                if not any(cells): raise ValueError('empty recipe')
                recipes[rid]={'output':item,'count':n,'station':station,'width':w,'height':h,'slots':cells}
            except (KeyError,TypeError,ValueError) as e: rejected[str(e)]+=1
        manifest={'authority':'reference_only','archive_sha256':digest(path),'version':meta,'counts':{k:len(v) for k,v in entries.items()},'recipe_types':dict(types),'crafting_projected':len(recipes),'crafting_rejected':dict(rejected),'item_tags':len(tags),'lang_pt_br':len(lang)}
        out.mkdir(parents=True,exist_ok=True)
        write(out/'mc26-manifest.json',manifest)
        write(out/'mc26-recipes.json',recipes)
        (out/'mc26-recipes.tsv').write_text('MIRA-SLOT-REFERENCE-V1\n'+''.join('\t'.join((rid,r['output'],str(r['count']),r['station'],str(r['width']),str(r['height']),';'.join('|'.join(c) if c else '-' for c in r['slots'])))+'\n' for rid,r in recipes.items()),encoding='utf-8')
        write(out/'mc26-registries.json',entries)
        write(out/'mc26-lang-pt_br.json',lang)
        names=[]
        for iid, item in sorted(items.items()):
            component=item.get('components',{}).get('minecraft:item_name',{})
            label=lang.get(component.get('translate','')) if isinstance(component,dict) else None
            if isinstance(label,str) and label.strip() and len(label)<=160 and not any(ord(c)<32 or ord(c)==127 for c in label):
                names.append(iid+'\t'+label.strip())
        (out/'mc26-names.tsv').write_text('MIRA-NAMES-V1\n'+''.join(x+'\n' for x in names),encoding='utf-8')
        write(out/'mc26-vanilla-data.json',data)
        return manifest

def import_wiki(path,out):
    with zipfile.ZipFile(path) as z:
        names=z.namelist()
        if len(names)>20000 or len(names)!=len(set(names)): raise ValueError('invalid wiki archive')
        pages=[]
        for n in sorted(names):
            if not n.endswith('/data.json'): continue
            d=read(z,n); m=d['metadata']; texts=[x['text'] for x in d['texts'] if isinstance(x.get('text'),str) and x['text'].strip()]
            pages.append({'source':m['url'],'title':m['title'],'captured':m['time'],'texts':texts})
        out.mkdir(parents=True,exist_ok=True)
        write(out/'wiki-reference.json',{'authority':'historical_reference_only','archive_sha256':digest(path),'pages':pages})
        return {'pages':len(pages),'nonempty_text_blocks':sum(len(p['texts']) for p in pages)}

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('archive',type=Path);p.add_argument('--wiki',type=Path);p.add_argument('--out',required=True,type=Path);a=p.parse_args()
    print(json.dumps(import_data(a.archive,a.out),indent=2))
    if a.wiki: print(import_wiki(a.wiki,a.out))
