# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/chase.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Draft each cycle's candidate (1 seat) against the drafter accepted before it (7 seats) and keep every deck.
usage: chase.py OUTDIR THREADS   (finished pairs are skipped)"""
import json, os, subprocess, sys
from pathlib import Path
R = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in"); sys.path.insert(0, str(R / "mtg/tools"))
from scorer_gen import full
OUT = Path(sys.argv[1]); OUT.mkdir(parents=True, exist_ok=True); th = sys.argv[2]
cards = json.loads((R / "mtg/data.nosync/human/fdn-cards.json").read_text())
N = R / "mtg/data.nosync/runs/bridge-draft/nets"; P = R / "mtg/data.nosync/pretrain/fdn-pick/net.safetensors"
net = lambda i: f"net:{P}" if i == "P" else i if ":" in i else f"net:{N}/{i}.safetensors"
pairs = [("i00650", "P"), ("i01060", "i00650"), ("i01460", "i01060"), ("i01860", "i01460"), ("i02275", "i01860"), ("i02675", "i02275"), ("i03080", "i02675"), ("i03480", "i03080"), ("i03890", "i03080"),
         ("i00650", "bot:heuristic"), ("i03080", "bot:heuristic"), ("i03890", "bot:heuristic"), ("P", "bot:heuristic")]
env = dict(os.environ, MTG_FORMAT="set:FDN", MTG_HUMAN_DECKS=str(R / "mtg/data.nosync/human/fdn-decks.jsonl"), MTG_HUMAN_POOLS=str(R / "mtg/data.nosync/human/fdn-pools.jsonl"), MTG_DECK_MODEL=str(R / "mtg/data.nosync/bridge/s-current.json"))
BIN = R / "mtg/target.nosync/release/mtg-draft"
for a, b in pairs:
    f = OUT / f"{a}-vs-{b.replace(':', '_')}.jsonl"
    if f.exists():
        continue
    log = OUT / "tmp.bin.zst"; log.unlink(missing_ok=True)
    r = subprocess.run([BIN, "arena", "--a", net(a), "--b", net(b), "--deals", "100", "--players", "8", "--threads", th, "--seed", "4242", "--quiet", "--log", str(log)], env=env, capture_output=True, text=True)
    if r.returncode:
        sys.exit(r.stderr)
    p = subprocess.run([BIN, "stats", "--log", str(log), "--threads", th], env=env, capture_output=True, text=True, check=True)
    rows = []
    for line in p.stdout.splitlines():
        j = json.loads(line)
        for s, seat in enumerate(j["game"]["seats"]):
            rows.append({"arm": int(j["policies"][s] == 0), "deal": j["deal"], "seat": s, "deck": full(seat["deck"], cards), "score": seat["score"]})
    tmp = f.with_suffix(".tmp"); tmp.write_text("".join(json.dumps(x) + "\n" for x in rows)); tmp.rename(f); log.unlink(missing_ok=True)
    print(f.name, len(rows), json.loads(r.stdout)["margin"], flush=True)
