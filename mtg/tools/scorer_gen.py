#!/usr/bin/env python3
"""Scorer data: drafts from a mix of drafters, decks built from every pool,
and real games between those decks played by one frozen play net.

usage: python3.12 mtg/tools/scorer_gen.py OUT_DIR PLAY_NET [--drafters SPEC,...]
       [--deals 50] [--games-per-deck 8] [--threads N] [--hours H]

Each batch OUT/bNNNNN/ (written atomically: a batch without `done` is
redone):
1. Draft arena (mtg-draft, the deck model in MTG_DECK_MODEL builds the decks):
   drafter A in one seat, drafter B in seven, DEALS deals x 8 rotations; A/B
   cycle through --drafters pairs batch by batch ("A|B,A|B,...").
2. Every seat's pool -> the builder's spells + basics split by colour (40).
3. Play arena (mtg-play, PLAY_NET vs itself) on those decks, about
   GAMES_PER_DECK games per deck, with --results (no log replay).
4. pools.jsonl: {"i", "drafter", "picks", "deck", "colors", "score"}
   (score = the draft's deck-model S*), games.jsonl: {"a", "b", "win_a"}
   (deck indices into pools.jsonl; deck a sits in seat 0; win_a 1 / 0 / 0.5).

Stop with Ctrl-C or by creating OUT/STOP; finished batches are kept and a
rerun continues after them.
"""
import argparse, json, os, random, subprocess, sys, time
from collections import Counter
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
EXE = ".exe" if os.name == "nt" else ""
H = REPO / "mtg/data.nosync/human"
BASIC = ["Plains", "Island", "Swamp", "Mountain", "Forest"]


def full(deck, cards):
    """The builder's spells (and nonbasic lands) + basics to 40, split by the spells' colours."""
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


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("play_net")
    ap.add_argument("--drafters", default=None, help="pairs A|B separated by commas (arena policy specs)")
    ap.add_argument("--deals", type=int, default=50)
    ap.add_argument("--games-per-deck", type=int, default=8)
    ap.add_argument("--threads", type=int, default=os.cpu_count())
    ap.add_argument("--hours", type=float, default=1e9)
    ap.add_argument("--draft-bin", default=str(REPO / f"mtg/target.nosync/release/mtg-draft{EXE}"))
    ap.add_argument("--play-bin", default=str(REPO / f"mtg/target.nosync/release/mtg-play{EXE}"))
    a = ap.parse_args()
    out = Path(a.out); out.mkdir(parents=True, exist_ok=True)
    cards = json.loads((H / "fdn-cards.json").read_text())
    pre = REPO / "mtg/data.nosync/pretrain/fdn-pick/net.safetensors"
    pairs = [p.split("|") for p in a.drafters.split(",")] if a.drafters else [
        [f"net:{pre}@1", f"net:{pre}@1"],   # sampled imitation everywhere
        [f"net:{pre}", f"net:{pre}@1"],
        ["bot:heuristic", f"net:{pre}@1"],
    ]
    env = dict(os.environ, MTG_FORMAT="set:FDN", MTG_HUMAN_DECKS=str(H / "fdn-decks.jsonl"), MTG_HUMAN_POOLS=str(H / "fdn-pools.jsonl"))
    env.setdefault("MTG_DECK_MODEL", str(H / "fdn-deck-model.json"))
    meta = {"play_net": a.play_net, "pairs": pairs, "deck_model": env["MTG_DECK_MODEL"], "games_per_deck": a.games_per_deck}
    (out / "meta.json").write_text(json.dumps(meta, indent=1))
    t_end = time.time() + a.hours * 3600
    b = 0
    while time.time() < t_end and not (out / "STOP").exists():
        d = out / f"b{b:05d}"
        if (d / "done").exists():
            b += 1
            continue
        d.mkdir(exist_ok=True)
        t0 = time.time()
        A, B = pairs[b % len(pairs)]
        seed = 1000 + b
        dlog = d / "draft.bin.zst"
        subprocess.run([a.draft_bin, "arena", "--a", A, "--b", B, "--deals", str(a.deals), "--players", "8",
                        "--threads", str(a.threads), "--seed", str(seed), "--quiet", "--log", str(dlog)],
                       check=True, env=env, stdout=subprocess.DEVNULL)
        p = subprocess.run([a.draft_bin, "stats", "--log", str(dlog), "--threads", str(a.threads)],
                           check=True, env=env, capture_output=True, text=True)
        pools = []
        for line in p.stdout.splitlines():
            j = json.loads(line)
            for s, seat in enumerate(j["game"]["seats"]):
                pools.append({"i": len(pools), "drafter": A if j["policies"][s] == 0 else B, "picks": seat["picks"],
                              "deck": full(seat["deck"], cards), "colors": seat["colors"], "score": seat["score"]})
        n = len(pools)
        deck_file = d / "decks.jsonl"
        deck_file.write_text("".join(json.dumps({"deck": q["deck"]}) + "\n" for q in pools))
        penv = dict(env, MTG_HUMAN_DECKS=str(deck_file)); penv.pop("MTG_HUMAN_POOLS", None)
        # The arena plays every deal twice (each policy in seat 0); with one net
        # on both sides the two games are the same, so only a_seat 0 is kept.
        deals = max(1, a.games_per_deck * n // 2)
        res = d / "results.jsonl"
        subprocess.run([a.play_bin, "arena", "--a", f"net:{a.play_net}", "--b", f"net:{a.play_net}", "--deals", str(deals),
                        "--players", "2", "--threads", str(a.threads), "--seed", str(seed), "--quiet", "--results", str(res)],
                       check=True, env=penv, stdout=subprocess.DEVNULL)
        games = []
        for line in res.read_text().splitlines():
            j = json.loads(line)
            if j["a_seat"] != 0:
                continue
            deal = j["deal"]; x = deal % n; y = (x + 1 + (deal // n) % (n - 1)) % n
            s0, s1 = j["scores"]
            games.append({"a": x, "b": y, "win_a": 1.0 if s0 > s1 else 0.0 if s1 > s0 else 0.5})
        (d / "pools.jsonl").write_text("".join(json.dumps(q) + "\n" for q in pools))
        (d / "games.jsonl").write_text("".join(json.dumps(g) + "\n" for g in games))
        dlog.unlink()
        (d / "done").write_text(json.dumps({"pools": n, "games": len(games), "secs": round(time.time() - t0), "pair": [A, B]}))
        print(f"b{b:05d}: {n} pools, {len(games)} games in {time.time() - t0:.0f}s ({A.split('/')[-1]} | {B.split('/')[-1]})", flush=True)
        b += 1


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        print("stopped; finished batches are kept", file=sys.stderr)
