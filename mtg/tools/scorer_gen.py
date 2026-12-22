#!/usr/bin/env python3
"""Scorer data: drafts from a mix of drafters, decks built from every pool,
and real games between those decks played by one frozen play net.

usage: python3.12 mtg/tools/scorer_gen.py OUT_DIR PLAY_NET [--set FDN]
       [--drafters SPEC,...] [--deals 50] [--games-per-deck 8] [--threads N] [--hours H]

Each batch OUT/bNNNNN/ (written atomically: a batch without `done` is
redone):
1. Draft arena (mtg-draft, the deck model in MTG_DECK_MODEL builds the decks):
   drafter A in one seat, drafter B in seven, DEALS deals x 8 rotations; A/B
   cycle through --drafters pairs batch by batch ("A|B,A|B,..."). The default
   pairs use the drafter trained on human picks (FDN has one); a set without
   it needs --drafters, e.g. "bot:heuristic|random".
2. Every seat's pool -> the builder's spells + basics split by colour (40).
3. Play arena (mtg-play, PLAY_NET vs itself) on those decks, about
   GAMES_PER_DECK games per deck, with --results (no log replay).
4. pools.jsonl: {"i", "drafter", "picks", "deck", "colors", "score"}
   (score = the draft's deck-model S*), games.jsonl: {"a", "b", "win_a"}
   (deck indices into pools.jsonl; deck a sits in seat 0; win_a 1 / 0 / 0.5).

Stop with Ctrl-C or by creating OUT/STOP ("now" in it: at once, losing the
batch in progress; anything else: after the current batch); finished batches
are kept and a rerun continues after them. --hours counts running time only
(kept in OUT/elapsed.json), so pausing doesn't use it up.

--job RUN_DIR runs it as a trainctl job (pause / resume from the dashboard):
RUN_DIR/config.json {"kind": "job", "cmd": ["{py}", "mtg/tools/scorer_gen.py",
OUT, NET, "--threads", "{threads}", "--job", "{run}"], "iters": BATCHES}; the
dashboard's stop writes RUN_DIR/STOP, which works like OUT/STOP, and its
start runs the command again. Progress goes to RUN_DIR/status.json and
log.jsonl (one row per batch).
"""
import argparse, json, os, random, subprocess, sys, time
from collections import Counter
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
EXE = ".exe" if os.name == "nt" else ""
sys.path[:0] = [str(REPO / "mtg/tools"), str(REPO / "selfplay/train")]
import set_files  # noqa: E402
from model import replace_file  # noqa: E402  (os.replace, retried while Windows has the file open)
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
    ap.add_argument("--set", default="FDN", help="set code, or a format as MTG_FORMAT writes it")
    ap.add_argument("--drafters", default=None, help="pairs A|B separated by commas (arena policy specs)")
    ap.add_argument("--deals", type=int, default=50)
    ap.add_argument("--games-per-deck", type=int, default=8)
    ap.add_argument("--threads", type=int, default=os.cpu_count())
    ap.add_argument("--hours", type=float, default=1e9, help="running time budget (pauses don't count)")
    ap.add_argument("--seed-base", type=int, default=1000, help="batch b uses seed SEED_BASE + b; a second computer making the same data needs another base")
    ap.add_argument("--batches", type=int, default=None, help="stop after this many finished batches")
    ap.add_argument("--job", default=None, help="trainctl job run directory (see above)")
    ap.add_argument("--draft-bin", default=str(REPO / f"mtg/target.nosync/release/mtg-draft{EXE}"))
    ap.add_argument("--play-bin", default=str(REPO / f"mtg/target.nosync/release/mtg-play{EXE}"))
    a = ap.parse_args()
    out = Path(a.out); out.mkdir(parents=True, exist_ok=True)
    cards = set_files.cards(a.set)
    pre = set_files.pick_net(a.set)
    if not a.drafters and not pre:
        ap.error(f"{set_files.fmt(a.set)} has no drafter trained on human picks: give --drafters")
    pairs = [p.split("|") for p in a.drafters.split(",")] if a.drafters else [
        [f"net:{pre}@1", f"net:{pre}@1"],   # sampled imitation everywhere
        [f"net:{pre}", f"net:{pre}@1"],
        ["bot:heuristic", f"net:{pre}@1"],
    ]
    set_files.same_set(out, a.set)
    env = set_files.env(a.set)
    meta = {"format": env["MTG_FORMAT"], "play_net": a.play_net, "pairs": pairs, "deck_model": env.get("MTG_DECK_MODEL") or "heuristic card values",
            "games_per_deck": a.games_per_deck}
    (out / "meta.json").write_text(json.dumps(meta, indent=1))
    job = Path(a.job) if a.job else None
    if job:
        (job / "ppo.pid").write_text(str(os.getpid()))
    stops = [out / "STOP"] + ([job / "STOP"] if job else [])

    def stop_state():
        for f in stops:
            if f.exists():
                return "now" if "now" in f.read_text() else "after"
        return None

    def run_child(cmd, env, capture=False):
        """Like subprocess.run(check=True), but kills the child at a STOP "now"."""
        with subprocess.Popen(cmd, env=env, stdout=subprocess.PIPE if capture else subprocess.DEVNULL, text=True) as p:
            if capture:
                out_text = p.communicate()[0]  # stats is quick; no polling needed
            else:
                while p.poll() is None:
                    if stop_state() == "now":
                        p.kill(); p.wait()
                        raise KeyboardInterrupt
                    time.sleep(2)
                out_text = None
        if p.returncode:
            raise subprocess.CalledProcessError(p.returncode, cmd)
        return out_text

    el_file = out / "elapsed.json"
    el0 = json.loads(el_file.read_text())["s"] if el_file.exists() else 0.0
    t_start = time.time()
    elapsed = lambda: el0 + time.time() - t_start
    done_batches = lambda: sum(1 for _ in out.glob("b*/done"))
    secs = []

    def status(note=""):
        el_file.write_text(json.dumps({"s": elapsed()}))
        if not job:
            return
        n = done_batches(); spb = sum(secs) / len(secs) if secs else None
        total = a.batches or (int(n + (a.hours * 3600 - elapsed()) / spb) if spb and a.hours < 1e8 else None)
        st = {"run": job.name, "iter": n, "iters": total, "elapsed_s": elapsed(), "sec_per_iter": spb,
              "eta_s": (total - n) * spb if total and spb else None, "updated": time.strftime("%F %T"), "note": note}
        tmp = job / "status.json.tmp"; tmp.write_text(json.dumps(st)); replace_file(tmp, job / "status.json")

    status("starting")
    try:
        loop(a, out, pairs, env, cards, run_child, stop_state, done_batches, elapsed, secs, status, job)
    except KeyboardInterrupt:
        status("paused")
        raise


def loop(a, out, pairs, env, cards, run_child, stop_state, done_batches, elapsed, secs, status, job):
    b = 0
    while elapsed() < a.hours * 3600 and not stop_state() and not (a.batches and done_batches() >= a.batches):
        d = out / f"b{b:05d}"
        if (d / "done").exists():
            b += 1
            continue
        d.mkdir(exist_ok=True)
        t0 = time.time()
        A, B = pairs[b % len(pairs)]
        seed = a.seed_base + b
        dlog = d / "draft.bin.zst"
        run_child([a.draft_bin, "arena", "--a", A, "--b", B, "--deals", str(a.deals), "--players", "8",
                   "--threads", str(a.threads), "--seed", str(seed), "--quiet", "--log", str(dlog)], env)
        stats_out = run_child([a.draft_bin, "stats", "--log", str(dlog), "--threads", str(a.threads)], env, capture=True)
        pools = []
        for line in stats_out.splitlines():
            j = json.loads(line)
            for s, seat in enumerate(j["game"]["seats"]):
                pools.append({"i": len(pools), "drafter": A if j["policies"][s] == 0 else B, "picks": seat["picks"],
                              "deck": full(seat["deck"], cards), "colors": seat["colors"], "score": seat["score"]})
        n = len(pools)
        deck_file = d / "decks.jsonl"
        deck_file.write_text("".join(json.dumps({"deck": q["deck"]}) + "\n" for q in pools))
        penv = dict(env, MTG_HUMAN_DECKS=str(deck_file)); penv.pop("MTG_HUMAN_POOLS", None)
        # With one net on both sides the arena's two seatings of a deal are the
        # same game: play one (--once; older binaries play both, so filter too).
        deals = max(1, a.games_per_deck * n // 2)
        res = d / "results.jsonl"
        run_child([a.play_bin, "arena", "--a", f"net:{a.play_net}", "--b", f"net:{a.play_net}", "--deals", str(deals),
                   "--players", "2", "--threads", str(a.threads), "--seed", str(seed), "--quiet", "--once", "--results", str(res)], penv)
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
        secs.append(time.time() - t0)
        if job:
            with open(job / "log.jsonl", "a") as f:
                f.write(json.dumps({"iter": done_batches(), "batch": b, "pools": n, "games": len(games),
                                    "collect_s": round(time.time() - t0, 1), "update_s": 0}) + "\n")
        status()
        print(f"b{b:05d}: {n} pools, {len(games)} games in {time.time() - t0:.0f}s ({A.split('/')[-1]} | {B.split('/')[-1]})", flush=True)
        b += 1
    status("paused" if stop_state() else "finished")


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        print("stopped; finished batches are kept", file=sys.stderr)
