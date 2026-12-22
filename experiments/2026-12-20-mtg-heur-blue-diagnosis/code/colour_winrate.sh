# Recovered verbatim from session transcript 4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl (Bash tool call at 2026-12-20T14:32:57.932Z UTC).
# Deck win rate by colour and colour pair in 8,000 heuristic self-play rooms; colour GIH vs 17Lands.
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg && python3.12 - <<'EOF' 2>&1 | grep -v Warn
import json,sys,math,collections
sys.path.insert(0,'tools'); import text_value as tv, card2vec as c1
COL=c1.COLORS; AB={'White':'W','Blue':'U','Black':'B','Red':'R','Green':'G'}
def cols(n):
    f=tv.face(n)
    if not f: return set()
    c=f.get('mana_cost') or {}
    sh=[str(x) for x in (c.get('shards') or [])] if c.get('type')=='Cost' else []
    return {col for col in COL if any(col in x for x in sh)}
cache={}
def cc(n):
    if n not in cache: cache[n]=cols(n)
    return cache[n]
def deckcols(deck):
    cnt=collections.Counter()
    for n in deck:
        for col in cc(n): cnt[col]+=1
    return frozenset(col for col,k in cnt.items() if k>=3)
W=collections.Counter(); G=collections.Counter(); PW=collections.Counter(); PG=collections.Counter(); NC=collections.Counter()
for line in open('data.nosync/heur-lab/sp/sp-heur.jsonl'):
    d=json.loads(line); dc=[deckcols(x) for x in d['decks']]
    for m in d['matches']:
        for g in m['games']:
            if g.get('winner') is None: continue
            for s in g['seats']:
                win=g['winner']==s
                for col in dc[s]: W[col]+=win; G[col]+=1
                key=''.join(AB[c] for c in COL if c in dc[s]); PW[key]+=win; PG[key]+=1
tot=sum(PG.values())
print("Self-play (heuristic x8, 8000 FDN rooms): game win rate of decks playing each colour (>=3 cards of it)")
for col in COL:
    w=W[col]/G[col]; print(f"  {col:6} {w:.3f} ±{1.96*math.sqrt(w*(1-w)/G[col]):.3f}  share of decks {G[col]/tot:.2f}")
print("By colour combination (>=1% of decks):")
for k,n in sorted(PG.items(),key=lambda kv:-PW[kv[0]]/kv[1]):
    if n/tot>=0.01: print(f"  {k:5} {PW[k]/n:.3f}  share {n/tot:.3f}")
# card-level: mean GIH by mono colour, self-play vs 17L
sp=json.load(open('data.nosync/heur-lab/sp/sp-heur.gih.json'))['cards']; hu=json.load(open('data.nosync/human/FDN-gih.json'))['cards']
print("Card level, average GIH win rate of mono-coloured cards (self-play | 17Lands humans):")
for col in COL:
    a=[v['gih_wr'] for n,v in sp.items() if v.get('gih_wr') and v['gih_games']>=1000 and cc(n)=={col}]
    b=[v['gih_wr'] for n,v in hu.items() if v.get('gih_wr') and v['gih_games']>=500 and cc(n)=={col}]
    print(f"  {col:6} {sum(a)/len(a):.3f} (n={len(a)}) | {sum(b)/len(b):.3f} (n={len(b)})")
EOF
