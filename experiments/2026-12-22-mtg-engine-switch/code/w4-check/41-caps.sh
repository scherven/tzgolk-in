. /private/tmp/claude-501/s/891920145250/scratchpad/w4check/env.sh
export MTG_HUMAN_DECKS=$W/decks.jsonl MTG_MAX_OBJECTS=86; A=$W/aky-new
rm -rf $O/cap2 $O/cap3 $O/cap-s2
$A collect --net $N4 --games 60 --seed 5 --threads 1 --lanes 30 --out $O/cap2
$A collect --net $N4 --games 60 --seed 5 --threads 1 --lanes 2 --out $O/cap3
for d in cap2 cap3; do $A replay-check --log $O/$d/games-00.bin.zst; $A stats --log $O/$d/games-00.bin.zst > $O/$d/stats.jsonl; done
cd $W; python3.12 compare.py $O/spec.json $O/cap2 $O/cap3
head -3 $O/cap2/notes.jsonl; wc -l $O/cap2/notes.jsonl
MTG_FLOOR_OFF=x true; $A collect --net $N4 --search sims=8,k=4,end=1,play=net,frac=0.1,all=1 --games 8 --seed 9 --threads 1 --out $O/cap-s2; cat $O/cap-s2/notes.jsonl
$A collect --net $N4 --search sims=8,k=4,end=1,play=net,frac=0.1,all=1 --games 8 --seed 9 --threads 1 --lanes 1 --out $O/cap-s3; cmp $O/cap-s2/notes.jsonl $O/cap-s3/notes.jsonl && echo same
python3 - <<'P'
import sys,pathlib,shutil,json
sys.path.insert(0,"/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools"); import model_tests as m
r=pathlib.Path("/private/tmp/claude-501/s/891920145250/scratchpad/w4check/out/run"); (r/"notes").mkdir(parents=True,exist_ok=True)
for a in ("cap2","cap-s2"):
    shutil.copy(r.parent/a/"notes.jsonl",r/"notes/i00000.jsonl"); (r/"log.jsonl").write_text(json.dumps({"iter":0,"games":60 if a=="cap2" else 8})+"\n")
    print(a, m.notes(r), m.cut_off(r))
P
MTG_FLOOR_QUICK=2 MTG_MAX_GAME_SECS=1000 $A check sound --games 1 --seed 1 --threads 1
