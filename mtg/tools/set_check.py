#!/usr/bin/env python3
"""Is a set or cube ready for training? Rooms of heuristic agents, checked for engine trouble.

usage: python3.12 mtg/tools/set_check.py --out DIR [--rooms 50] [--seed 1] [--threads 6]
           [--allow-unsupported] [--agents heuristic*8] [--bin MTG] [--names-bin MTG-17L] FORMAT ...
       python3.12 mtg/tools/set_check.py --out DIR --files ROOMS.jsonl ... [--limit 1000]

FORMAT is set:CODE or cube:NAME:LIST[:N]. For each one: draft, build and play
--rooms rooms (12 games each), then count
  unfinished  games that got stuck, were rejected, crashed or hit a limit
              (any of these blocks training on the set)
  refusals    moves the engine offered and then refused, with the cards behind them
  ms/game     engine time per game (compare only within one call: it depends
              on the machine's load), decisions with a real choice, turns
  unknown     cards in play whose name the nets' vocabulary doesn't know: they
              reach a net as "unknown card". Face-down cards have no name;
              others are two-part cards the vocabulary lists as "A // B".
Intervals are 95%, over games. DIR/NAME.jsonl holds the rooms, DIR/NAME.json
the summary; formats with a summary are skipped, and a run that was stopped
starts its current format again. --files summarises rooms that exist already.
"""
import argparse
import collections
import itertools
import json
import os
import signal
import subprocess
import sys
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[2]
CHILD = {"p": None}


def stop(*_):
    if CHILD["p"]:
        CHILD["p"].terminate()
    sys.exit(130)


def label(fmt: str) -> str:
    return "-".join(fmt.split(":")[:2])


def vocabulary(fmt: str, names_bin: str) -> set:
    out = subprocess.run([names_bin, "cards"], env={**os.environ, "MTG_FORMAT": fmt}, stdout=subprocess.PIPE, text=True, check=True).stdout
    return set(json.loads(out))


def mean_ci(x) -> list:
    x = np.asarray(x, dtype=float)
    return [round(float(x.mean()), 4), round(float(1.96 * x.std() / max(1, len(x)) ** 0.5), 4)]


def summarise(path: Path, limit, names_bin: str) -> dict:
    ends, bad_cards, unknown = collections.Counter(), collections.Counter(), collections.Counter()
    ms, refused, choices, turns, seen, fmt, banned, commit = [], [], [], [], 0, None, [], None
    with open(path) as h:
        for line in itertools.islice(h, limit):
            r = json.loads(line)
            if fmt is None:
                f = r["format"]
                fmt = f"set:{f['code']}" if f["kind"] == "set" else f"cube:{f['name']}:{f['list']}:{f['cards_per_pack']}"
                banned, commit, known = r["banned"], r.get("phase_commit"), vocabulary(fmt, names_bin)
            for g in (g for m in r["matches"] for g in m["games"]):
                ends[g["end"]["kind"]] += 1
                ms.append(g["ms"])
                turns.append(g["turns"])
                choices.append(sum(d["n"] > 1 for d in g["decisions"]))
                refused.append(sum(d.get("r", 0) for d in g["decisions"]))
                for x in g.get("refusals", []):
                    bad_cards[f"{x['waiting']} | {(x['cards'] or ['?'])[0]}"] += 1
                for n in (n for side in g["drawn"] for n in side):
                    seen += 1
                    if n not in known and n.split(" // ")[0] not in known:
                        unknown[n] += 1
    n = len(ms)
    down = unknown.pop("", 0)
    return {"format": fmt, "phase_commit": commit, "games": n, "banned": banned, "vocabulary": len(known),
            "ends": dict(ends), "unfinished": n - ends["game_over"], "unfinished_max95": round(3 / n, 5) if ends["game_over"] == n else None,
            "refusals_per_game": mean_ci(refused), "games_with_refusal": mean_ci(np.array(refused) > 0),
            "ms_per_game": mean_ci(ms), "ms_median": float(np.median(ms)), "ms_p99": float(np.percentile(ms, 99)), "ms_max": int(max(ms)),
            "choices_per_game": mean_ci(choices), "ms_per_choice": round(sum(ms) / max(1, sum(choices)), 3), "turns": mean_ci(turns),
            "unknown_named": round(sum(unknown.values()) / max(1, seen), 5), "face_down": round(down / max(1, seen), 5),
            "unknown_top": unknown.most_common(12), "refusal_top": bad_cards.most_common(12)}


def row(s: dict) -> str:
    f = lambda v, k=1: f"{v[0] * k:.3g} ± {v[1] * k:.2g}"  # noqa: E731
    return (f"| {label(s['format'])} | {s['vocabulary']} | {len(s['banned'])} | {s['games']} | {s['unfinished']} | {f(s['refusals_per_game'], 100)} "
            f"| {f(s['ms_per_game'])} | {s['ms_p99']:.0f} / {s['ms_max']} | {f(s['choices_per_game'])} | {s['ms_per_choice']} | {f(s['turns'])} "
            f"| {100 * s['unknown_named']:.2f}% | {100 * s['face_down']:.2f}% |")


HEAD = ("| format | cards | banned | games | unfinished | refusals per 100 games | ms per game | p99 / max | choices per game | ms per choice | turns | unknown | face down |\n"
        "|---|---|---|---|---|---|---|---|---|---|---|---|---|")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("formats", nargs="*")
    ap.add_argument("--files", nargs="*", type=Path, default=[])
    ap.add_argument("--limit", type=int, default=None, help="with --files: rooms read from each")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--rooms", type=int, default=50)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--threads", type=int, default=6)
    ap.add_argument("--agents", default="heuristic*8")
    ap.add_argument("--allow-unsupported", action="store_true", help="keep the cards phase flags as unsupported in the packs")
    ap.add_argument("--bin", default=str(REPO / "mtg/data.nosync/heur-lab/bin/mtg8"))
    ap.add_argument("--names-bin", default=str(REPO / "mtg/target.nosync/release/mtg-17l"))
    a = ap.parse_args()
    signal.signal(signal.SIGTERM, stop)
    signal.signal(signal.SIGINT, stop)
    a.out.mkdir(parents=True, exist_ok=True)
    print(HEAD, flush=True)
    jobs = [(a.out / f"{label(f)}.json", f, None) for f in a.formats] + [(a.out / f"{p.stem}.json", None, p) for p in a.files]
    for out, fmt, file in jobs:
        if not out.exists():
            if fmt:
                file, tmp = out.with_suffix(".jsonl"), out.with_suffix(".part")
                if not file.exists():
                    tmp.unlink(missing_ok=True)
                    with open(out.with_suffix(".log"), "w") as log:
                        CHILD["p"] = subprocess.Popen([a.bin, "run", "--format", fmt, "--agents", a.agents, "--rooms", str(a.rooms), "--seed", str(a.seed),
                                                       "--threads", str(a.threads), "--out", str(tmp)] + ["--allow-unsupported"] * a.allow_unsupported, stdout=log, stderr=log)
                        if CHILD["p"].wait():
                            print(f"{fmt}: failed, see {out.with_suffix('.log')}: {out.with_suffix('.log').read_text()[-300:]}", flush=True)
                            continue
                    os.replace(tmp, file)
            s = summarise(file, a.limit, a.names_bin)
            tmp = out.with_suffix(".json.tmp")
            tmp.write_text(json.dumps(s, indent=1))
            os.replace(tmp, out)
        print(row(json.loads(out.read_text())), flush=True)


if __name__ == "__main__":
    main()
