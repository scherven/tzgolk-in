#!/bin/bash
# After tzgolk/base moved to the faster engine (67b16c33ba): rebuild mtg's programs, run our tests, and compare the new
# programs with those of before (target.nosync/before-engine-merge): rooms with a trace, and net self-play.
kill $SSH_AGENT_PID 2>/dev/null
unset MTG_PHASE MTG_FORMAT RUSTFLAGS
export CARGO_BUILD_JOBS=8
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in; cd $R/mtg || exit 1
O=data.nosync/lab/perfws/after-merge; mkdir -p $O; OLD=target.nosync/before-engine-merge; NEW=target.nosync/release
git -C $R log --oneline -1; git -C $R diff --stat; git -C phase.nosync log --oneline -1
nice -n 15 cargo build --release -p mtg-room -p mtg-ai || { echo "DONE build failed"; exit 1; }
rc=0
nice -n 15 cargo test --release -p mtg-room -p mtg-ai -- --test-threads 4 || { rc=1; echo "TESTS FAILED"; }
python3.12 $R/experiments/2026-12-22-infra-compile-time/code/room_check.py $PWD/$OLD $PWD/$NEW $PWD/$O/rooms || { rc=1; echo "ROOMS DIFFER"; }
N=net:play=$PWD/data.nosync/runs/play-steps/nets/i00080.safetensors+combat=1; K=$PWD/data.nosync/runs/floor-round2/decks.jsonl
export MTG_FORMAT=set:FDN
for a in old new; do
  [ $a = old ] && b=$OLD || b=$NEW; rm -f $O/games-$a.jsonl
  /usr/bin/time -p nice -n 5 $b/mtg games --format set:FDN --a $N --b $N --decks-a $K --decks-b $K --games 200 --seed 777 --threads 4 --out $O/games-$a.jsonl 2>&1 | tail -6
done
python3.12 - $O <<'PY' || rc=1
import json, sys
def clean(x):
    if isinstance(x, dict): return {k: clean(v) for k, v in x.items() if not any(k == c or k.endswith("_" + c) for c in ("secs", "ms", "time", "elapsed", "wall"))}
    return [clean(v) for v in x] if isinstance(x, list) else x
a, b = (sorted(json.dumps(clean(json.loads(l)), sort_keys=True) for l in open(f"{sys.argv[1]}/games-{s}.jsonl")) for s in ("old", "new"))
bad = sum(x != y for x, y in zip(a, b)) + abs(len(a) - len(b))
print(f"net games: {len(a)} old, {len(b)} new, {bad} differ"); sys.exit(bad > 0 or not a)
PY
echo "DONE rc=$rc"; exit $rc
