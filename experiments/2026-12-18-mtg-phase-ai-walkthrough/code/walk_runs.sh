# Recovered verbatim from session transcript 4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl (Bash tool call at 2026-12-19T04:19:51.413Z UTC).
# The two walkthrough rooms (draft room, play room), seed 20261218, iter binary of 2026-12-18.
S=/private/tmp/claude-501/s/619014157578/scratchpad/walk && P=$PWD/data.nosync; rm -f $S/x*.jsonl $S/y.jsonl $S/t.jsonl $S/room.jsonl; target.nosync/iter/mtg run --format set:FDN --agents "net:pick=$P/pretrain/fdn-pick/net.safetensors,heuristic*7" --rooms 1 --seed 20261218 --threads 2 --trace --out $S/draft.jsonl 2>&1 | grep -v loaded; target.nosync/iter/mtg run --format set:FDN --agents "net:play=$P/bridge/nets/play-accepted-c00.safetensors,heuristic*7" --rooms 1 --seed 20261218 --threads 2 --trace --out $S/play.jsonl 2>&1 | grep -v loaded; ls -la $S; head -c 1500 $S/draft.jsonl; echo; python3 -c "
import json;d=json.loads(open('$S/draft.jsonl').readline());print(list(d.keys()))
for k,v in d.items():
  print(k, type(v).__name__, (len(v) if hasattr(v,'__len__') else v))"
