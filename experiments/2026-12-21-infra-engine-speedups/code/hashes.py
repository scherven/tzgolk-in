#!/usr/bin/env python3.12
"""Fingerprint every decision of logged games with one harness build, and compare two builds.
usage: hashes.py run TAG BIN [THREADS]     writes perfws/ab/hash/TAG/<log>.txt (finished files are kept)
       hashes.py cmp TAG1 TAG2 [FIELDS]    FIELDS: comma list, default all: cand (legal moves), inputs (the net's),
                                           state, view, final (whole JSON), bare, vbare, fbare (the same three without
                                           the fields only a screen reads)
Level 2 (state and view at every decision, forced ones included) for the first games of each log, level 1 (legal moves
and net inputs) for all of them. MTG_DISPLAYED=1 in the environment makes the new engine work out the screen's fields."""
import os, re, subprocess, sys
W = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/perfws"
LAB = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab"
DECKS = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/runs/bridge/decks/current.jsonl"
LOGS = [  # name, set, checked targets, file, games at level 2
    ("fdn0", "FDN", "1", f"{LAB}/sp-c08/c000/games-00.bin.zst", 30),
    ("fdn-m1", "FDN", "0", f"{W}/ab/same/FDN-steps-start-1-100-old-mtg-play11/games-00.bin.zst", 30),
    ("dsk-m1", "DSK", "0", f"{W}/ab/same/DSK-steps-dsk-near-1-100-old-mtg-play11/games-00.bin.zst", 30),
    ("dsk", "DSK", "1", f"{W}/logs/dsk-a/games-00.bin.zst", 30),
    ("ktk", "KTK", "1", f"{W}/logs/ktk-a/games-00.bin.zst", 30),
    ("fdn-m1b", "FDN", "0", f"{W}/ab/same/FDN-steps-start-2-100-old-mtg-play11/games-00.bin.zst", 0),
    ("dsk-m1b", "DSK", "0", f"{W}/ab/same/DSK-steps-dsk-near-2-100-old-mtg-play11/games-00.bin.zst", 0),
    ("dsk2", "DSK", "1", f"{W}/logs/dsk-a/games-01.bin.zst", 0),
    ("ktk2", "KTK", "1", f"{W}/logs/ktk-a/games-01.bin.zst", 0),
    ("dskb", "DSK", "0", f"{W}/logs/dsk-b/games-00.bin.zst", 0),
    ("ktkb", "KTK", "0", f"{W}/logs/ktk-b/games-00.bin.zst", 0),
    # sampled worlds played on by the heuristic, as a search would: positions the logs never reach
    ("fdn0-roll", "FDN", "1", f"{LAB}/sp-c08/c000/games-02.bin.zst", 0),
    ("fdn-m1-roll", "FDN", "0", f"{W}/ab/same/FDN-steps-start-2-100-old-mtg-play11/games-00.bin.zst", 0),
    ("dsk-roll", "DSK", "1", f"{W}/logs/dsk-a/games-00.bin.zst", 0),
    ("ktk-roll", "KTK", "1", f"{W}/logs/ktk-a/games-00.bin.zst", 0),
]
ALL = ["cand", "inputs", "state", "view", "final", "bare", "vbare", "fbare"]
cmd = sys.argv[1]
if cmd == "run":
    tag, binary, threads = sys.argv[2], sys.argv[3], sys.argv[4] if len(sys.argv) > 4 else "2"
    d = f"{W}/ab/hash/{tag}"
    os.makedirs(d, exist_ok=True)
    for name, st, chk, log, deep in LOGS:
        for level in ([2, 1] if deep else [1]):
            out = f"{d}/{name}-{level}.txt"
            if os.path.exists(out):
                continue
            decks = DECKS if st == "FDN" else f"{W}/logs/in/heur-{st}.jsonl"
            env = dict(os.environ, MTG_FORMAT=f"set:{st}", MTG_HUMAN_DECKS=decks, MTG_PHASE=f"{W}/phase-data", MTG_CHECK_TARGETS=chk)
            a = [binary, "perf", "--log", log, "--hash", str(level), "--threads", threads, "--out", out + ".part"]
            if level == 2:
                a += ["--max", str(deep)]
            if name.endswith("-roll"):
                a += ["--mode", "rollout", "--every", "2", "--at", "16", "--worlds", "1", "--depth", "20"]
            r = subprocess.run(["nice", "-n", "10", *a], env=env, capture_output=True, text=True)
            if r.returncode:
                sys.exit(f"{name} level {level}: rc {r.returncode}\n{r.stderr[-3000:]}")
            os.rename(out + ".part", out)
            t = open(out).read()
            print(f"{name} level {level}: {t.count(' ok ')} games replayed, {t.count(' ERR ')} errors, {t.count('PANIC')} panics", flush=True)
else:
    a, b = f"{W}/ab/hash/{sys.argv[2]}", f"{W}/ab/hash/{sys.argv[3]}"
    fields = sys.argv[4].split(",") if len(sys.argv) > 4 else ALL
    bad = 0
    for f in sorted(set(os.listdir(a)) & set(os.listdir(b))):
        if not f.endswith(".txt"):
            continue
        x, y = open(f"{a}/{f}").read().splitlines(), open(f"{b}/{f}").read().splitlines()
        assert len(x) == len(y), f
        diff = {k: 0 for k in fields}
        other = issued = 0
        for l, m in zip(x, y):
            g = lambda t, k: (re.search(rf"\b{k} ([0-9a-f]+)", t) or [0, "none"])[1]
            for k in fields:
                diff[k] += g(l, k) != g(m, k)
            other += re.sub(r"\b(" + "|".join(ALL) + r") [0-9a-f]+", "", l) != re.sub(r"\b(" + "|".join(ALL) + r") [0-9a-f]+", "", m)
            issued += int(g(l, "issued"), 10)
        bad += any(diff.values()) or other > 0
        print(f"{f}: {len(x)} games, {issued} decisions (forced ones included), games that differ: {diff}, in the result {other}")
    print("EQUAL" if not bad else "DIFFERENT")
    sys.exit(1 if bad else 0)
