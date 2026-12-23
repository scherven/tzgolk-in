"""Second part: rounds with early nets, half of them near the two panics. python hunt_early.py JOB THREADS
Same job shape as hunt.py: state.json, rounds.jsonl, notes/rNNN.jsonl; game records deleted."""
import collections, json, os, shutil, subprocess, sys, time
from pathlib import Path
REPO = Path(__file__).resolve().parents[3]
RUNS = REPO / "mtg/data.nosync/runs"
job, threads = Path(sys.argv[1]), sys.argv[2]
ARMS = json.loads((RUNS / "fq-lab/arms.json").read_text())["arms"]
OFF = {a.lower(): ",".join(v["off"]) for a, v in ARMS.items()}
net = lambda run, i: RUNS / run / "nets" / f"i{i:05d}.safetensors"
plan = [("fq-l3", 20, 0, 3000030), ("fq-l1r", 40, 0, 1000046), ("fq-l1r", 40, 20, 1000046)]  # the two rounds themselves
seed = 910000001
for k in range(300):  # near the panics
    run, i = (("fq-l3", 20), ("fq-l1r", 40))[k % 2]
    plan.append((run, i, (0, 20)[(k // 2) % 2] if i > 20 else 0, seed + k))
spread = [r for r in ("fq-a1", "fq-a2", "fq-a3", "fq-f1", "fq-f2", "fq-f3", "fq-n1", "fq-n2", "fq-n3", "fq-o1", "fq-o2r", "fq-o3", "fq-t1", "fq-t2", "fq-t3",
                      "fq-v1", "fq-v2", "fq-v3", "fq-l1r", "fq-l2", "fq-l3")]
for k in range(300):
    run, i = spread[k % len(spread)], (10, 20, 30, 40)[(k // len(spread)) % 4]
    plan.append((run, i, (0, 10, 20, 30)[(k // 7) % 4] if i > 10 else 0, seed + 300 + k))
plan = [(r, i, min(p, i - 10), s) for r, i, p, s in plan]
ENV = {"MTG_FORMAT": "set:FDN", "MTG_DECK_MODEL": str(REPO / "mtg/data.nosync/human/fdn-deck-model.json"),
       "MTG_HUMAN_DECKS": str(REPO / "mtg/data.nosync/human/fdn-decks.jsonl")}
state = job / "state.json"
k = json.loads(state.read_text())["next"] if state.exists() else 0
(job / "notes").mkdir(exist_ok=True)
while k < len(plan):
    run, i, past, s = plan[k]
    assert net(run, i).exists() and net(run, past).exists(), (run, i, past)
    off = OFF[run[3]]
    out = job / "round"
    shutil.rmtree(out, ignore_errors=True)
    cmd = [str(job / "bin/aky-play.exe"), "collect", "--net", str(net(run, i)), "--out", str(out), "--games", "1000", "--players", "2",
           "--threads", threads, "--lanes", "128", "--seed", str(s), "--past", str(net(run, past)), "--past-prob", "0.2"]
    (job / "status.json").write_text(json.dumps({"run": job.name, "iter": k, "iters": len(plan), "note": f"round {k}: {run} i{i}", "time": time.time()}))
    t0 = time.time()
    c = subprocess.Popen(cmd, env={**os.environ, **ENV, "MTG_FLOOR_OFF": off}, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
    try:
        err, stood = c.communicate(timeout=600)[1], False
    except subprocess.TimeoutExpired:
        c.kill()
        err, stood = c.communicate()[1], True
    kinds = collections.Counter()
    if (out / "notes.jsonl").exists():
        shutil.copyfile(out / "notes.jsonl", job / "notes" / f"r{k:03d}.jsonl")
        kinds.update(json.loads(line)["kind"] for line in (out / "notes.jsonl").read_text().splitlines())
    shutil.rmtree(out, ignore_errors=True)
    row = {"round": k, "run": run, "net": i, "past": past, "seed": s, "cmd": [x.replace(str(REPO), "{repo}") for x in cmd], "env": {"MTG_FLOOR_OFF": off},
           "secs": round(time.time() - t0, 1), "rc": c.returncode, "stood_still": stood, "notes": dict(kinds), **({"stderr": err[-800:]} if c.returncode and not stood else {})}
    with open(job / "rounds.jsonl", "a") as f:
        f.write(json.dumps(row) + "\n")
    k += 1
    state.write_text(json.dumps({"next": k}))
(job / "status.json").write_text(json.dumps({"run": job.name, "iter": k, "iters": len(plan), "note": "done", "time": time.time()}))
