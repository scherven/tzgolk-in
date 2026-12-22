# Recovered verbatim from session transcript
# ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a0720a46bfcccd2f2.jsonl
# subagent 'Train on champion self-play (session 2, 2026-09-09 16:37-21:20 EDT)'. Each '#####' line is one Bash tool call (UTC timestamp, tool id).
# $S / $SCRATCH = that session's scratchpad (wiped); $K = rs/data/net/ckpt (now rs/data.nosync/net/ckpt).

##### 2026-09-09T20:39:35.320Z Bash toolu_01DSQEDtDhE4qihoLLu7qHoX
set -e
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
D=$S/champ-frozen
mkdir -p $D
cd $R/data/replay-champ
# hard-link the SEALED shards only; never the .part
for f in gen0020-000-*.tzr gen0020-001-*.tzr gen0020-002-*.tzr gen0020-003-*.tzr; do
  [ -e "$D/$f" ] || ln "$f" "$D/$f"
done
cp schema.json $D/schema.json
python3 - "$D" <<'PY'
import json,sys,os,glob
d=sys.argv[1]
shards=sorted(os.path.basename(p) for p in glob.glob(os.path.join(d,"*.tzr")))
m=json.load(open("/Users/simonchervenak/Documents/GitHub/tzgolk-in/rs/data/replay-champ/manifest.json"))
m["shards"]=shards
m["frozen_note"]="hard-link snapshot of the four sealed shards; .part deliberately excluded"
json.dump(m,open(os.path.join(d,"manifest.json"),"w"),indent=2)
open(os.path.join(d,"latest"),"w").write(shards[-1])
print(json.dumps(m,indent=2))
PY
ls -la $D
