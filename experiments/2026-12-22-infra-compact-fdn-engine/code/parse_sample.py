"""Splits a macOS `sample` call graph of mtg-play (one worker thread) into phase / net / our own code. A sample goes to the outermost frame that matches."""
import re,sys
from collections import Counter
f=sys.argv[1]
body=open(f,errors='replace').read().split('Call graph:')[1].split('Total number')[0].splitlines()
nodes=[]
for l in body:
    m=re.match(r'^([ +!:|]*)(\d+) (.*)$',l)
    if m: nodes.append((len(m[1]),int(m[2]),re.sub(r'\s+\(in .*','',m[3])))
def cat(name,infloor):
    head=re.search(r'Cs[0-9A-Za-z]+_\d+(engine|phase_ai|phase_ast|mtg_ai|mtg_room|selfplay)',name)
    if 'selfplay2nn' in name: return 'net'
    if re.search(r'GameState|game_object|object_map|GameObject',name) and re.search(r'clone|drop',name): return 'phase: copy/free state'
    if head and head[1] in('engine','phase_ai','phase_ast'): return 'phase: rules' if head[1]=='engine' else 'phase: other'
    if re.search(r'8PlayGame.*(6encode|13encode|15action_features|12encode|legal$)|PlayDecision.*(encode|features|assign)|_6mtg_ai7encoder|mtg_ai6extras',name): return 'ours: net inputs'
    if 'heuristic' in name and 'mtg_room' in name: return 'ours: heuristic scores'
    return None
acc=Counter(); fl=Counter(); tot=0
th=[i for i,n in enumerate(nodes) if n[2].startswith('Thread_')]+[len(nodes)]
for a,b in zip(th,th[1:]):
    seg=nodes[a:b]
    if not any('to_move_inner' in n[2] for n in seg): continue
    tot=seg[0][1]; kids=[0]*len(seg); st=[]
    par=[None]*len(seg)
    for i,(d,n,name) in enumerate(seg):
        while st and seg[st[-1]][0]>=d: st.pop()
        if st: par[i]=st[-1]; kids[st[-1]]+=n
        st.append(i)
    C=[None]*len(seg); F=[False]*len(seg)
    for i,(d,n,name) in enumerate(seg):
        p=par[i]; F[i]=(p is not None and F[p]) or 'floor_check' in name
        C[i]=C[p] if p is not None and C[p] else cat(name,F[i])
        self=n-kids[i]
        if self>0:
            c=C[i] or 'ours: rest'
            acc[c]+=self
            if F[i]: fl[c]+=self
print(f,'samples',tot)
for k,v in acc.most_common(): print(f'  {k:26} all {v/tot:.3f}   inside floor_check {fl[k]/tot:.3f}')
