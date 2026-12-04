#!/usr/bin/env python3
"""Summarize what each enemy did in a `capture-dump combat` output, to write timelines.

Usage:
    python3 tools/mob_actions.py <combat.txt>

The file must be UTF-8 (convert it first if PowerShell saved it as UTF-16).
For every enemy type (base and name id) it prints the actions used and, for every enemy,
its non auto-attack actions with the seconds since it entered combat
(C = cast started, A = action landed, D = defeated).
"""
import re,sys,collections
base={};name={};lvl={}
uses=collections.defaultdict(list)   # actor -> [(t,action,kind,detail)]
first={}
def ts(s):
    h,m,x=s.split(':'); return int(h)*3600+int(m)*60+float(x)
for line in open(sys.argv[1]):
    p=line.split()
    if len(p)<3: continue
    t=ts(p[0]); k=p[1]
    if k=='SPAWN':
        a=p[2]; base[a]=int(p[4]); name[a]=int(p[6]); lvl[a]=int(p[8])
    m=re.match(r'\S+ (ACTION|CAST)\s+(\w+) -> (\w+) action (\d+)(.*)',line)
    if m:
        kind,src,dst,act,rest=m.groups()
        for a in (src,dst):
            if a.startswith('4') and a not in first: first[a]=t
        if src.startswith('4'):
            uses[src].append((t,int(act),kind,dst,rest.strip()))
    m=re.match(r'\S+ DEFEAT\s+(\w+)',line)
    if m and m.group(1) in first: uses[m.group(1)].append((t,-1,'DEFEAT','',''))
bybase=collections.defaultdict(list)
for a,u in uses.items(): bybase[(base.get(a),name.get(a))].append(a)
for (b,n),actors in sorted(bybase.items(),key=lambda x:str(x[0])):
    c=collections.Counter(x[1] for a in actors for x in uses[a] if x[2]=='ACTION')
    print(f'== base {b} name {n} actors {len(actors)} levels {sorted({lvl.get(a) for a in actors})} actions {dict(c)}')
    for a in actors:
        seq=[f'{x[0]-first[a]:.1f}s {x[2][0]}{x[1]}' + ('' if x[1] in (870,871,872) or x[2]=='DEFEAT' else f'[{x[4][:60]}]') for x in uses[a] if not (x[1] in (870,871,872))]
        if seq: print('  ',a,'lvl',lvl.get(a),' | '.join(seq))
