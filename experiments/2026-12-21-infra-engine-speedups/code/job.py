"""The engine speedups' builds, checks and timings as one trainctl job. usage: job.py RUN_DIR THREADS ITEM ...
ITEM: build:ARM[:JOBS] | tiny | check:STEPS | extra        Everything lies in mtg/data.nosync/lab/perfws/e149 (programs bin/, results tiny/ and check/).
Finished work is kept: after a stop or a power loss the same start goes on. RUN_DIR/STOP or SIGTERM ends it. A failed item ends the job."""
import json, os, signal, subprocess, sys, time
from pathlib import Path
RUN, THREADS, ITEMS = Path(sys.argv[1]).resolve(), sys.argv[2], sys.argv[3:]
REPO = next(p for p in RUN.parents if (p / "mtg/tools/engine_check.py").is_file())
E = Path(os.environ.get("E149", REPO / "mtg/data.nosync/lab/perfws/e149"))
child = None
def save(name, text):
    (RUN / f"{name}.tmp").write_text(text); os.replace(RUN / f"{name}.tmp", RUN / name)
def status(i, note):
    save("status.json", json.dumps({"run": RUN.name, "iter": i, "iters": len(ITEMS), "updated": time.strftime("%F %T"), "note": note}))
def end(*_):
    if child and child.poll() is None:
        child.send_signal(signal.SIGTERM); child.wait()
    status(at, f"stopped in {ITEMS[at]}"); sys.exit(130)
def command(item):
    kind, *x = item.split(":"); py = sys.executable
    if kind == "build": return [py, str(E / "build.py"), *x]
    if kind == "extra": return [py, str(E / "speed_extra.py"), str(E / "check")]
    c = [py, str(REPO / "mtg/tools/engine_check.py"), "--old", str(E / "bin/old"), "--new", str(E / "bin/new"), "--cards", str(E / "cards"), "--threads", THREADS]
    return c + (["--out", str(E / "tiny"), "--tiny"] if kind == "tiny" else ["--out", str(E / "check"), "--steps", x[0]])
at = 0; save("ppo.pid", str(os.getpid())); signal.signal(signal.SIGTERM, end); signal.signal(signal.SIGINT, end)
for at, item in enumerate(ITEMS):
    log = RUN / f"{item.replace(':', '-').replace(',', '')}.log"
    with open(log, "a") as f:
        f.write(f"--- {time.strftime('%F %T')}\n"); f.flush(); child = subprocess.Popen(command(item), cwd=REPO, stdout=f, stderr=subprocess.STDOUT)
    while child.poll() is None:
        if (RUN / "STOP").exists(): end()
        last = log.read_text(errors="replace").strip().splitlines()[-1:]; status(at, f"{item}: {last[0][:150] if last else ''}"); time.sleep(5)
    print(f"{time.strftime('%F %T')} {item}: exit code {child.returncode}", flush=True)
    if child.returncode:
        status(at, f"{item}: exit code {child.returncode}, see {log.name}"); sys.exit(child.returncode)
at = len(ITEMS); status(at, "done")
