"""Two timings that engine_check's step E doesn't have. usage: speed_extra.py CHECK_DIR [--tiny]   (needs the logs of its steps A to D)
search:  search-like work on one thread: from every 8th decision 2 sampled worlds, 20 decisions each. Cycles, instructions, CPU seconds.
threads: self-play on 10 threads, 64 lanes, combat one creature at a time, FDN: games per second, start-up left out by `collect` itself.
Arms take turns: old, new, old again, and backwards in every second round. Every run is kept in CHECK_DIR/extra.jsonl; the same call goes on.
CHECK_DIR/STOP or SIGTERM ends it. Prints new/old and old again/old with 95% intervals over the pairs."""
import argparse, json, os, shutil, signal, subprocess, sys, time
from pathlib import Path
E = Path(__file__).resolve().parent; REPO = next(p for p in E.parents if (p / "mtg/tools/engine_check.py").is_file())
sys.path.insert(0, str(REPO / "mtg/tools")); sys.dont_write_bytecode = True
import engine_check as ec
B = E / os.environ.get("BIN", "bin")  # where the two programs are
out, tiny = Path(sys.argv[1]).resolve(), "--tiny" in sys.argv
c = ec.Check(argparse.Namespace(out=str(out), old=str(B / "old"), new=str(B / "new"), data=None, cards=str(E / "cards"), procs=0, threads=10, tiny=tiny, reps=1, steps=""))
me = json.loads((out / "run.json").read_text())
for k in ("old", "new"):
    if ec.sha1(c.bin[k]) != me[k]["sha1"]: sys.exit(f"bin/{k} is not the program that {out} was made with")
F, child = out / "extra.jsonl", None
def end(*_):
    if child and child.poll() is None: os.killpg(child.pid, signal.SIGTERM); child.wait()
    sys.exit(130)
signal.signal(signal.SIGTERM, end); signal.signal(signal.SIGINT, end)
def go(cmd, env):
    global child
    with open(out / "runs/extra.log", "w") as f: child = subprocess.Popen(cmd, env=env, stdin=subprocess.DEVNULL, stdout=f, stderr=subprocess.STDOUT, start_new_session=True)
    while child.poll() is None:
        if (out / "STOP").exists(): (out / "STOP").unlink(); end()
        time.sleep(0.1)
    text = (out / "runs/extra.log").read_text(errors="replace")
    if child.returncode: sys.exit(f"exit code {child.returncode}: {text[-600:]}")
    return text
done = {(r["kind"], r["work"], r["round"], r["arm"]): r for r in map(json.loads, F.read_text().splitlines())} if F.exists() else {}
arms = ("old", "new", "old again")
S = [("search", "FDN-1-1", i) for i in range(1)] if tiny else [("search", w, i) for i in range(3) for w in ("FDN-1-1", "DSK-1-1", "KTK-1-1", "FDN-0-1")]
S += [("threads", "FDN-1", i) for i in range(1 if tiny else 6)]
for n, (kind, work, i) in enumerate(S):
    for arm in arms if n % 2 == 0 else arms[::-1]:
        if (kind, work, i, arm) in done: continue
        b = str(c.bin[arm.split()[0]]); part = out / "runs/extra.part"; shutil.rmtree(part, ignore_errors=True)
        if kind == "search":
            s = work.split("-"); log = out / f"runs/play-{work}-old.out/games-00.bin.zst"
            t = go([b, "perf", "--log", str(log), "--mode", "rollout", "--threads", "1", "--max", "1" if tiny else "40"], c.env(s[0], 1))
            r = json.loads([l for l in t.splitlines() if l.startswith("{")][-1]); r = {"cyc": r["gcycles"], "ins": r["ginstr"], "cpu": r["user_s"] + r["sys_s"], "errors": r["errors"], "games": r["games"]}
        else:
            go([b, "collect", "--net", str(c.file("nets/FDN-1.safetensors")), "--out", str(part), "--games", "20" if tiny else "1000", "--threads", "10", "--lanes", "64", "--seed", str(101 + i)], c.env("FDN", 1))
            r = json.loads((part / "done").read_text()); r = {"games_per_s": r["games_per_s"], "secs": r["secs"], "games": r["games"], "records": r["records"], "load": os.getloadavg()[0]}
            shutil.rmtree(part, ignore_errors=True)
        done[kind, work, i, arm] = r = {"kind": kind, "work": work, "round": i, "arm": arm, **r}
        with open(F, "a") as f: f.write(json.dumps(r) + "\n")
        print(time.strftime("%H:%M:%S"), json.dumps(r), flush=True)
res = {}
for kind, units in (("search", ("cyc", "ins", "cpu")), ("threads", ("games_per_s",))):
    for u in units:
        P = [[done[k, w, i, a][u] for a in arms] for k, w, i in S if k == kind]
        res[f"{kind}: {u}"] = {"new/old": ec.interval([n / ((o + p) / 2) for o, n, p in P]), "old again/old": ec.interval([p / o for o, _, p in P]), "old": sum(o + p for o, _, p in P) / 2 / len(P), "new": sum(n for _, n, _ in P) / len(P)}
bad = [k for k in S if len({(done[(*k, a)].get("errors"), done[(*k, a)]["games"], done[(*k, a)].get("records")) for a in arms}) > 1]
(out / "extra.json").write_text(json.dumps({"results [mean, half width of the 95% interval, pairs]": res, "arms differ in games, records or errors": bad}, indent=1))
print((out / "extra.json").read_text()); sys.exit(1 if bad else 0)
