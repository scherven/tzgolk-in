#!/usr/bin/env python3
"""Do RL-drafted decks win more real games than decks the human-imitation
net drafts? usage: draft_real_games.py ARM_RUN NET_ITER PLAY_NET OUT_DIR [deals]

1. Draft arena (deck model of ARM_RUN): ARM net in one seat vs the
   pretrained net (ARM's i00000) in seven, 100 deals, logged.
2. Basics added to every built deck the same way (16 or 17 lands to reach
   40, split by the colours of the spells).
3. Decks file: RL deck, pretrained deck, alternating. The play layer deals
   deck a = deal % n and b = (a + 1 + (deal / n) % (n - 1)) % n, so about
   half the games pair an RL deck with a pretrained one.
4. Play arena, PLAY_NET vs itself, logged; replay to get each game's deal
   and winner; RL decks' win rate in the mixed games (colours checked
   against the decks to make sure the mapping is right)."""
import json, os, random, subprocess, sys
from collections import Counter
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
EXE = ".exe" if os.name == "nt" else ""; H = REPO / "mtg/data.nosync/human"
arm, it, play_net, out = Path(sys.argv[1]), sys.argv[2], sys.argv[3], Path(sys.argv[4])
deals = int(sys.argv[5]) if len(sys.argv) > 5 else 2000
out.mkdir(parents=True, exist_ok=True)
cards = json.loads((H / "fdn-cards.json").read_text())
env = dict(os.environ, MTG_FORMAT="set:FDN", MTG_HUMAN_DECKS=str(H / "fdn-decks.jsonl"), MTG_HUMAN_POOLS=str(H / "fdn-pools.jsonl"))
env["MTG_DECK_MODEL"] = json.loads((arm / "env.json").read_text())["MTG_DECK_MODEL"].replace("{repo}", str(REPO))
draft = str(arm / f"bin/mtg-draft{EXE}")
dlog = out / "draft.bin.zst"
if not dlog.exists():
    r = subprocess.run([draft, "arena", "--a", f"net:{arm}/nets/{it}.safetensors", "--b", f"net:{arm}/nets/i00000.safetensors",
                        "--deals", "100", "--players", "8", "--threads", "2", "--seed", "21", "--quiet", "--log", str(dlog)],
                       capture_output=True, text=True, env=env)
    (out / "draft_arena.json").write_text(r.stdout)
    if r.returncode:
        sys.exit(r.stderr)
rl, pre = [], []
p = subprocess.run([draft, "stats", "--log", str(dlog)], capture_output=True, text=True, env=env)
for line in p.stdout.splitlines():
    j = json.loads(line)
    for s, seat in enumerate(j["game"]["seats"]):
        (rl if j["policies"][s] == 0 else pre).append(seat["deck"])
print(f"drafted: {len(rl)} RL decks, {len(pre)} pretrained decks")
BASIC = ["Plains", "Island", "Swamp", "Mountain", "Forest"]


def full(deck):
    spells = [c for c in deck if not cards[c]["land"]]
    n_land = 40 - len(deck)
    cnt = Counter()
    for c in spells:
        for k in range(5):
            if cards[c]["colors"] & (1 << k):
                cnt[k] += 1
    tot = sum(cnt.values()) or 1
    share = {k: n_land * v / tot for k, v in cnt.items()}
    lands = {k: int(v) for k, v in share.items()}
    for k in sorted(share, key=lambda k: share[k] - lands[k], reverse=True)[: n_land - sum(lands.values())]:
        lands[k] += 1
    if not cnt:
        lands = {0: n_land}
    return deck + [BASIC[k] for k, v in lands.items() for _ in range(v)]


def colors(deck):
    m = 0
    for c in deck:
        m |= cards[c]["colors"]
    return "".join(ch for k, ch in enumerate("WUBRG") if m & (1 << k))


random.seed(5)
pre = random.sample(pre, len(rl))
decks = []
for a, b in zip(rl, pre):
    decks += [full(a), full(b)]
bad = [d for d in decks if len(d) != 40]
print("deck sizes", Counter(len(d) for d in decks), "lands", Counter(sum(cards[c]["land"] for c in d) for d in decks))
df = out / "decks.jsonl"
df.write_text("".join(json.dumps({"deck": d}) + "\n" for d in decks))
penv = dict(env, MTG_HUMAN_DECKS=str(df))
penv.pop("MTG_HUMAN_POOLS", None)
plog = out / "play.bin.zst"
done = out / "play_arena.json"  # written once the arena has finished
playbin = str(REPO / f"mtg/target.nosync/release/mtg-play{EXE}")
r = None if done.exists() else subprocess.run([playbin, "arena", "--a", f"net:{play_net}", "--b", f"net:{play_net}", "--deals", str(deals), "--players", "2",
                    "--threads", "3", "--seed", "9", "--quiet", "--log", str(plog)], capture_output=True, text=True, env=penv)
if r is not None:
    if r.returncode:
        sys.exit(r.stderr)
    done.write_text(r.stdout)
n = len(decks)
w = {"rl_vs_pre": [0, 0], "same": 0, "colour_mismatch": 0, "no_winner": 0}
p = subprocess.run([playbin, "stats", "--log", str(plog), "--threads", "4"], capture_output=True, text=True, env=penv)
for line in p.stdout.splitlines():
    j = json.loads(line)
    deal = j["deal"]
    a = deal % n
    b = (a + 1 + (deal // n) % (n - 1)) % n
    g = j["game"]
    if g["colors"] != [colors(decks[a]), colors(decks[b])]:
        w["colour_mismatch"] += 1
        continue
    if a % 2 == b % 2:
        w["same"] += 1
        continue
    if g["winner"] is None:
        w["no_winner"] += 1
        continue
    rl_seat = 0 if a % 2 == 0 else 1
    w["rl_vs_pre"][0] += int(g["winner"] == rl_seat)
    w["rl_vs_pre"][1] += 1
k, m = w["rl_vs_pre"]
w["rl_win"] = round(k / max(m, 1), 4)
w["ci95"] = round(1.96 * (0.25 / max(m, 1)) ** 0.5, 4)
(out / "result.json").write_text(json.dumps(w, indent=1))
print(json.dumps(w))
