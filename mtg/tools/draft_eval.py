#!/usr/bin/env python3
"""Real-games test of a drafter: do its decks beat the base drafter's decks
when a judge play net plays both? Like draft_real_games.py, for any drafter
spec (search included), with arena --results instead of log replays.

usage: python3.12 mtg/tools/draft_eval.py OUT_DIR ARM_SPEC JUDGE_NET [--set FDN]
       [--base SPEC] [--draft-deals 100] [--play-deals 6000] [--threads N]

1. Draft arena: ARM in one seat vs BASE in seven (MTG_DECK_MODEL is the
   scorer the arm sees, e.g. for search); its margin is the predicted gain.
2. Decks: the builder's spells + basics (scorer_gen.full); ARM and BASE decks
   interleaved.
3. Play arena, JUDGE vs itself, one game per deal (a_seat 0): the ARM decks'
   win rate in mixed pairings, with a 95% interval.

The judge should be a play net that did not label the arm's scorer data
(a path, or any arena policy spec, e.g. bot:heuristic). With OUT_DIR
holding another run's draft_arena.json and decks.jsonl, only the play step
runs: the same decks under another judge.
Resumable: each step's output is kept and skipped on a rerun.
"""
import argparse, json, os, random, re, subprocess, sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "mtg/tools"))
import set_files  # noqa: E402
from scorer_gen import full  # noqa: E402

EXE = ".exe" if os.name == "nt" else ""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("arm")
    ap.add_argument("judge")
    ap.add_argument("--set", default="FDN", help="set code, or a format as MTG_FORMAT writes it")
    ap.add_argument("--base", default=None, help="default: the drafter trained on human picks (FDN has one), else bot:heuristic")
    ap.add_argument("--draft-deals", type=int, default=100)
    ap.add_argument("--play-deals", type=int, default=6000)
    ap.add_argument("--threads", type=int, default=os.cpu_count())
    ap.add_argument("--seed", type=int, default=21)
    ap.add_argument("--draft-bin", default=str(REPO / f"mtg/target.nosync/release/mtg-draft{EXE}"))
    ap.add_argument("--play-bin", default=str(REPO / f"mtg/target.nosync/release/mtg-play{EXE}"))
    a = ap.parse_args()
    out = Path(a.out); out.mkdir(parents=True, exist_ok=True)
    set_files.same_set(out, a.set)
    cards = set_files.cards(a.set)
    env = set_files.env(a.set)
    deck_model = env.get("MTG_DECK_MODEL") or "heuristic card values"
    if a.base is None:
        pre = set_files.pick_net(a.set)
        a.base = f"net:{pre}" if pre else "bot:heuristic"
    (out / "meta.json").write_text(json.dumps({"format": env["MTG_FORMAT"], **vars(a), "deck_model": deck_model}, indent=1))
    dlog, darena = out / "draft.bin.zst", out / "draft_arena.json"
    if not darena.exists():
        r = subprocess.run([a.draft_bin, "arena", "--a", a.arm, "--b", a.base, "--deals", str(a.draft_deals), "--players", "8",
                            "--threads", str(a.threads), "--seed", str(a.seed), "--quiet", "--log", str(dlog)],
                           capture_output=True, text=True, env=env)
        if r.returncode:
            sys.exit(r.stderr)
        darena.write_text(r.stdout)
    decks_file = out / "decks.jsonl"
    if not decks_file.exists():
        p = subprocess.run([a.draft_bin, "stats", "--log", str(dlog), "--threads", str(a.threads)],
                           capture_output=True, text=True, env=env, check=True)
        arm, base = [], []
        for line in p.stdout.splitlines():
            j = json.loads(line)
            for s, seat in enumerate(j["game"]["seats"]):
                (arm if j["policies"][s] == 0 else base).append(full(seat["deck"], cards))
        random.seed(5)
        base = random.sample(base, len(arm))
        decks = [d for pair in zip(arm, base) for d in pair]
        decks_file.write_text("".join(json.dumps({"deck": d}) + "\n" for d in decks))
    n = sum(1 for _ in decks_file.open())
    res = out / "results.jsonl"
    if not (out / "play_arena.json").exists():
        penv = dict(env, MTG_HUMAN_DECKS=str(decks_file)); penv.pop("MTG_HUMAN_POOLS", None)
        judge = a.judge if re.match(r"(net|bot|search):|random$", a.judge) else f"net:{a.judge}"
        r = subprocess.run([a.play_bin, "arena", "--a", judge, "--b", judge, "--deals", str(a.play_deals),
                            "--players", "2", "--threads", str(a.threads), "--seed", "9", "--quiet", "--once", "--results", str(res)],
                           capture_output=True, text=True, env=penv)
        if r.returncode:
            sys.exit(r.stderr)
        (out / "play_arena.json").write_text(r.stdout)
    k = m = same = 0
    for line in res.read_text().splitlines():
        j = json.loads(line)
        if j["a_seat"] != 0:
            continue
        x = j["deal"] % n; y = (x + 1 + (j["deal"] // n) % (n - 1)) % n
        if x % 2 == y % 2:
            same += 1
            continue
        s0, s1 = j["scores"]
        if s0 == s1:
            continue
        arm_seat = 0 if x % 2 == 0 else 1
        k += int((s0 > s1) == (arm_seat == 0)); m += 1
    pred = json.loads(darena.read_text())
    result = {"arm": a.arm, "deck_model": deck_model, "predicted_margin": pred["margin"], "predicted_ci95": pred["margin_ci95"],
              "arm_win": round(k / max(m, 1), 4), "ci95": round(1.96 * (0.25 / max(m, 1)) ** 0.5, 4), "mixed_games": m, "same_side_games": same}
    (out / "result.json").write_text(json.dumps(result, indent=1))
    print(json.dumps(result))


if __name__ == "__main__":
    main()
