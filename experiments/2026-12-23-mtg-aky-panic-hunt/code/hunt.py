"""Play rounds of games with saved nets on one aky-play program and keep only the notes: python hunt.py JOB THREADS [ROUNDS=300].

A trainctl job: JOB/bin/aky-play.exe is the program, JOB/state.json the next round (so it resumes), JOB/rounds.jsonl one row
a round (command, env, seconds, notes by kind, whether it stood still), JOB/notes/rNNN.jsonl the notes themselves.
Game records are deleted when a round ends."""
import collections, json, os, shutil, subprocess, sys, time
from pathlib import Path
REPO = Path(__file__).resolve().parents[3]
RUNS = REPO / "mtg/data.nosync/runs"
job, threads = Path(sys.argv[1]), sys.argv[2]
rounds = int(sys.argv[3]) if len(sys.argv) > 3 else 300
OFF = {"a": "", "b": "", "n": "free_block,free_attack,lost_attacker,needless_chump,small_target", "l": "land,land_first,land_colour",
       "o": "play_first,mulligan,keep", "t": "idle_step,unused_mana,harmful,swing_back"}
DIRS = {"l1": "fq-l1r", "o2": "fq-o2r"}  # the two trained again on the fixed program


def net(arm, seed, half=False):
    d = RUNS / DIRS.get(f"{arm}{seed}", f"fq-{arm}{seed}") / "nets-avg"
    last = 170 if arm == "b" else 120
    p = d / f"i{60 if half else last:05d}.safetensors"
    return p if p.exists() else d / f"i{last:05d}.safetensors"


ENV = {"MTG_FORMAT": "set:FDN", "MTG_DECK_MODEL": str(REPO / "mtg/data.nosync/human/fdn-deck-model.json"),
       "MTG_HUMAN_DECKS": str(REPO / "mtg/data.nosync/human/fdn-decks.jsonl")}
state = job / "state.json"
k = json.loads(state.read_text())["next"] if state.exists() else 0
(job / "notes").mkdir(exist_ok=True)
arms = "ablotn"
while k < rounds:
    arm, seed = arms[k % 6], 1 + (k // 6) % 3
    other = arms[(k % 6 + 1 + (k // 18) % 5) % 6]
    past = net(other, 1 + (k // 6 + 1) % 3, half=(k // 90) % 2 == 1)
    out = job / "round"
    shutil.rmtree(out, ignore_errors=True)
    cmd = [str(job / "bin/aky-play.exe"), "collect", "--net", str(net(arm, seed)), "--out", str(out), "--games", "1000", "--players", "2",
           "--threads", threads, "--lanes", "128", "--seed", str(900000001 + k), "--past", str(past), "--past-prob", "0.5"]
    env = {**ENV, "MTG_FLOOR_OFF": OFF[arm]}
    (job / "status.json").write_text(json.dumps({"run": job.name, "iter": k, "iters": rounds, "note": f"round {k}: {arm}{seed}", "time": time.time()}))
    t0 = time.time()
    c = subprocess.Popen(cmd, env={**os.environ, **env}, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
    try:
        err = c.communicate(timeout=600)[1]
        stood = False
    except subprocess.TimeoutExpired:
        c.kill()
        err, stood = c.communicate()[1], True
    kinds = collections.Counter()
    if (out / "notes.jsonl").exists():
        shutil.copyfile(out / "notes.jsonl", job / "notes" / f"r{k:03d}.jsonl")
        kinds.update(json.loads(line)["kind"] for line in (out / "notes.jsonl").read_text().splitlines())
    shutil.rmtree(out, ignore_errors=True)
    row = {"round": k, "arm": f"{arm}{seed}", "cmd": [x.replace(str(REPO), "{repo}") for x in cmd], "env": {"MTG_FLOOR_OFF": OFF[arm]}, "secs": round(time.time() - t0, 1),
           "rc": c.returncode, "stood_still": stood, "notes": dict(kinds), **({"stderr": err[-800:]} if c.returncode and not stood else {})}
    with open(job / "rounds.jsonl", "a") as f:
        f.write(json.dumps(row) + "\n")
    k += 1
    state.write_text(json.dumps({"next": k}))
(job / "status.json").write_text(json.dumps({"run": job.name, "iter": k, "iters": rounds, "note": "done", "time": time.time()}))
