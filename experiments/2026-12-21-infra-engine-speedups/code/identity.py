#!/usr/bin/env python3.12
"""Does the changed engine play the same games? Runs all checks, several single-thread processes at a time.
usage: identity.py ROUND NEW HARNESS_OLD HARNESS_NEW THREADS     ROUND: 1 (needed before training restarts) or 2 (more of it)
Each check is one step with its own log in perfws/ab/ident/<binary>/NAME.log; finished steps (NAME.done holds the exit code)
are not repeated, so a stopped run goes on where it was. Ctrl-C / SIGTERM stop the running steps."""
import glob, os, signal, subprocess, sys, time
S = os.path.dirname(os.path.abspath(__file__))
R = "/Users/simonchervenak/Documents/GitHub/tzgolk-in"
LAB = f"{R}/mtg/data.nosync/lab"
W = f"{LAB}/perfws"
OLD = f"{LAB}/bin/mtg-play11"
PY = "/Library/Frameworks/Python.framework/Versions/3.12/bin/python3.12"
rnd, new, hold, hnew, threads = int(sys.argv[1]), *map(os.path.abspath, sys.argv[2:5]), int(sys.argv[5])
out = f"{W}/ab/ident/{os.path.basename(new)}"
os.makedirs(out, exist_ok=True)
FDN = f"{R}/mtg/data.nosync/runs/bridge/decks/current.jsonl"
decks = lambda s: FDN if s == "FDN" else f"{W}/logs/in/heur-{s}.jsonl"
NET = {("FDN", 0): f"{R}/mtg/data.nosync/runs/bridge-play/nets/i01960.safetensors", ("FDN", 1): f"{LAB}/nets/steps-start.safetensors",
       ("DSK", 0): f"{W}/logs/in/c08-dsk-near.safetensors", ("DSK", 1): f"{W}/logs/in/steps-dsk-near.safetensors",
       ("KTK", 0): f"{W}/logs/in/c08-ktk-near.safetensors", ("KTK", 1): f"{W}/logs/in/steps-ktk-near.safetensors"}
base = {"MTG_PHASE": f"{W}/phase-data", "MTG_MAX_GAME_SECS": "1000"}
steps = []  # (name, threads, command, environment)
games, seeds = (100, "1,2,3") if rnd == 1 else (200, "11,12,13,14,15")
for (s, mode), net in NET.items():  # self-play of both builds, every record file equal
    steps.append((f"same-{s}-mode{mode}-r{rnd}", 1, [PY, f"{R}/mtg/tools/engine_ab.py", "same", OLD, new, "--dir", f"{W}/ab/same", "--set", s, "--decks",
                  decks(s), "--net", net, "--games", str(games), "--seeds", seeds, "--phase", f"{W}/phase-data"], {"MTG_CHECK_TARGETS": "0"}))
sp = [f for c in range(20) for f in sorted(glob.glob(f"{LAB}/sp-c08/c{c:03d}/games-0*.zst"))]
ph = sorted(glob.glob(f"{R}/mtg/data.nosync/bridge/phase0/dep/c*/games-0*.zst"))
own = lambda s, x: sorted(glob.glob(f"{W}/logs/{s}-{x}/games-0*.zst"))
def replay(name, logs, s, chk, audit, n=1):
    e = {"MTG_FORMAT": f"set:{s}", "MTG_HUMAN_DECKS": decks(s), "MTG_CHECK_TARGETS": chk}
    if audit:
        e["PHASE_PAYMENT_PLAN_AUDIT"] = "1"
    steps.append((name, n, [PY, f"{S}/replays.py", new, f"{out}/{name}.jsonl", str(n), *logs], e))
if rnd == 1:  # logged games must replay; with the audit on, every shortcut is compared with the full answer
    for i in range(3):
        replay(f"replay-fdn-{i}", sp[1 + i * 4:5 + i * 4], "FDN", "1", False)
        replay(f"audit-fdn-{i}", sp[13 + i:14 + i], "FDN", "1", True)
    for s in ("dsk", "ktk"):
        replay(f"audit-{s}-b", own(s, "b"), s.upper(), "0", True)
    for s, n in (("FDN", "steps-start"), ("DSK", "steps-dsk-near")):  # mode 1, the old engine's games of the same-* steps
        replay(f"audit-{s}-mode1", [f"{W}/ab/same/{s}-{n}-{i}-100-old-mtg-play11/games-00.bin.zst" for i in (1, 2, 3)], s, "0", True)
    steps.append(("hash-old", 2, [PY, f"{S}/hashes.py", "run", "old", hold, "2"], {}))
    steps.append(("hash-new", 2, [PY, f"{S}/hashes.py", "run", os.path.basename(new), hnew, "2"], {}))
    steps.append(("hash-shown", 2, [PY, f"{S}/hashes.py", "run", os.path.basename(new) + "-shown", hnew, "2"], {"MTG_DISPLAYED": "1"}))
else:
    for i in range(10):
        replay(f"replay2-fdn-{i}", sp[20 + i * 10:30 + i * 10], "FDN", "1", False)
    for i in range(8):
        replay(f"replay2-phase0-{i}", ph[i::8], "FDN", "1", False)
        replay(f"audit2-fdn-{i}", sp[17 + 0:20][i::8] + ph[i * 2:i * 2 + 2], "FDN", "1", True)
    for s in ("dsk", "ktk"):
        replay(f"audit2-{s}-a", own(s, "a"), s.upper(), "1", True)
    for s, n in (("FDN", "steps-start"), ("DSK", "steps-dsk-near"), ("KTK", "steps-ktk-near")):
        replay(f"audit2-{s}-mode1", sorted(glob.glob(f"{W}/ab/same/{s}-{n}-1?-200-old-mtg-play11/games-0*.zst")), s, "0", True)
running = {}
def stop(*_):
    for p, *_x in running.values():
        p.terminate()
    sys.exit(130)
signal.signal(signal.SIGINT, stop); signal.signal(signal.SIGTERM, stop)
todo = [s for s in steps if s[2] and not os.path.exists(f"{out}/{s[0]}.done")]
bad = [s[0] for s in steps if os.path.exists(f"{out}/{s[0]}.done") and open(f"{out}/{s[0]}.done").read().strip() != "0"]
t0 = time.time()
while todo or running:
    used = sum(n for _, n, _ in running.values())
    for s in list(todo):
        if used + s[1] <= threads:
            f = open(f"{out}/{s[0]}.log", "w")
            running[s[0]] = (subprocess.Popen(["nice", "-n", "10", *s[2]], env={**os.environ, **base, **s[3]}, stdout=f, stderr=subprocess.STDOUT), s[1], f)
            used += s[1]
            todo.remove(s)
    for name, (p, n, f) in list(running.items()):
        if p.poll() is not None:
            f.close()
            t = open(f"{out}/{name}.log").read().strip().splitlines()
            # replays.py ends with rc 0 even when a game doesn't replay
            rc = p.returncode or int(any("mismatch" in l and " 0 mismatches, 0 runs with an error code" not in l and " logs, " in l for l in t))
            open(f"{out}/{name}.done", "w").write(str(rc))
            bad += [name] if rc else []
            print(f"[{time.time() - t0:5.0f}s] {name}: rc {rc}  {t[-1] if t else ''}", flush=True)
            del running[name]
    time.sleep(0.5)
print("ALL PASSED" if not bad else f"FAILED: {', '.join(bad)}")
sys.exit(1 if bad else 0)
