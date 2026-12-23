. /private/tmp/claude-501/s/891920145250/scratchpad/w4check/env.sh
export MTG_HUMAN_DECKS=$W/decks.jsonl; P=$R/mtg/target.nosync/release/mtg-play
$P spec > $O/spec-p.json; $P entities $O/ent-p.f32
rm -rf $O/p-4 $O/p-1 $O/a-1
time $P collect --net $N4 --games 12 --seed 5 --threads 1 --out $O/p-4
time $P collect --net $N1 --games 12 --seed 5 --threads 1 --out $O/p-1
$A collect --net $N4 --games 12 --seed 5 --threads 1 --out $O/a-4
$A collect --net $N1 --games 12 --seed 5 --threads 1 --out $O/a-1
for d in p-4 p-1; do $P stats --log $O/$d/games-00.bin.zst > $O/$d/stats.jsonl; done
for d in a-4 a-1; do $A stats --log $O/$d/games-00.bin.zst > $O/$d/stats.jsonl; done
cmp $O/ent.f32 $O/ent-p.f32 && echo same entities
python3.12 - <<'P'
import json,os
o="/private/tmp/claude-501/s/891920145250/scratchpad/w4check/out/"
a,b=json.load(open(o+"spec.json")),json.load(open(o+"spec-p.json"))
for k in sorted(set(a)|set(b)):
    if a.get(k)!=b.get(k): print("spec differs in",k,str(a.get(k))[:200],"|",str(b.get(k))[:200])
for x,y in (("a-4","p-4"),("a-1","p-1")):
    fa,fb=[sorted(os.listdir(o+d+"/s00")) for d in (x,y)]
    print(x,y,"same shard files",fa==fb,fa)
    da,db=[json.load(open(o+d+"/done")) for d in (x,y)]; print("done keys same",da.keys()==db.keys(),da.keys()^db.keys())
P
cd $W; for d in p-4 p-1 a-4 a-1; do python3.12 compare.py $O/spec.json $O/$d; done
cd $R; ls mtg/data.nosync/runs/play-steps/*.pt
for d in p-4 a-4; do python3.12 experiments/2026-12-22-mtg-engine-switch/code/w4/parity.py $O/spec.json mtg/data.nosync/runs/mt-a1/state.pt $N4 $O/$d $O/ent.f32 | tail -2; done
