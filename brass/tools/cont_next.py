#!/usr/bin/env python3
"""Queue: wait for a service, train 4p-cont for 24 h, then measure it.

    service.py start brass-cont-next --log brass/data.nosync/runs/brass-cont-next.log -- \\
        /usr/local/bin/python3.12 brass/tools/cont_next.py --wait brass-pottery

1. Wait until --wait has stopped (three checks a minute apart).
2. Run campaigns/cont-next.json (24 h from its first start; the deadline is
   kept in runs/brass-cont-next.stop_at, so a restart keeps it).
3. Measure the last net: run_curve.py vs 3 x 4p-b and 3 x 4p-a, and the last
   net vs i12060 both ways. Writes bench/cont-next-summary.txt.

Every step resumes: SIGTERM or Ctrl-C stops it cleanly, start again to go on.
"""
import argparse, json, signal, subprocess, sys, time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
D = ROOT / "brass/data.nosync"
NETS = D / "runs/4p-cont/nets"
BASE = 12060
ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
ap.add_argument("--wait", default="")
ap.add_argument("--campaign", default="brass/ai/campaigns/cont-next.json")
ap.add_argument("--deals", type=int, default=4000)
ap.add_argument("--bench", default="brass/data.nosync/bench", help="where results go")
a = ap.parse_args()
BENCH = ROOT / a.bench
BENCH.mkdir(parents=True, exist_ok=True)

stopping, child = False, None


def say(s):
    print(f"{time.strftime('%F %T')}  {s}", flush=True)


def on_signal(sig, frame):
    global stopping
    stopping = True
    if child and child.poll() is None:
        child.send_signal(signal.SIGTERM)


signal.signal(signal.SIGTERM, on_signal)
signal.signal(signal.SIGINT, on_signal)


def check_stop():
    if stopping:
        say("stopped; start again to resume")
        sys.exit(0)


def run(cmd, **kw):
    global child
    check_stop()
    child = subprocess.Popen([str(c) for c in cmd], cwd=ROOT, **kw)
    out = child.communicate()[0]
    check_stop()
    if child.returncode:
        sys.exit(f"failed ({child.returncode}): {' '.join(map(str, cmd))}")
    return out


def running(name):
    r = subprocess.run([sys.executable, "selfplay/tools/service.py", "status", name], cwd=ROOT, capture_output=True, text=True)
    return r.returncode != 0 or ": running" in r.stdout  # a failed check is not evidence it stopped


done_train = D / "runs/brass-cont-next.trained"
if a.wait and not done_train.exists():
    say(f"waiting for {a.wait} to stop")
    idle = 0
    while idle < 3:
        idle = 0 if running(a.wait) else idle + 1
        for _ in range(60):
            check_stop()
            time.sleep(1)
    say(f"{a.wait} has stopped")

if not done_train.exists():
    say("training 4p-cont")
    run(["/usr/local/bin/python3.12", "selfplay/tools/campaign.py", a.campaign])
    # campaign.py also exits 0 when stopped early (service.py stop signals it, not us).
    deadline = float((D / "runs/brass-cont-next.stop_at").read_text())
    if time.time() < deadline - 60:
        say("training stopped before its deadline; start again to resume")
        sys.exit(0)
    done_train.touch()

last = max(int(p.stem[1:]) for p in NETS.glob("i*.safetensors"))
step = max(1000, (last - BASE) // 6 // 1000 * 1000)
its = sorted({BASE, *range(BASE // 1000 * 1000 + step, last, step), last})
say(f"measuring i{last}")
curve = run([sys.executable, "brass/tools/run_curve.py", "4p-cont", "--at", ",".join(map(str, its)),
             "--deals", a.deals, "--out", BENCH / "run_curve.jsonl"], stdout=subprocess.PIPE, text=True)
print(curve, flush=True)

h2h_f = BENCH / "cont_next_h2h.jsonl"
got = {}
if h2h_f.exists():
    for line in h2h_f.read_text().splitlines():
        r = json.loads(line)
        got[(r["a"], r["b"])] = r
for x, y in ((last, BASE), (BASE, last)):
    if (x, y) not in got:
        out = run([ROOT / "brass/ai/target/release/brass-sp", "arena", "--a", f"net:{NETS}/i{x:05d}.safetensors",
                   "--b", f"net:{NETS}/i{y:05d}.safetensors", "--deals", a.deals, "--players", "4",
                   "--threads", "12", "--seed", "77", "--quiet"], stdout=subprocess.PIPE, text=True)
        r = json.loads(out)
        got[(x, y)] = {"a": x, "b": y, "margin": r["margin"], "ci95": r["margin_ci95"]}
        with open(h2h_f, "a") as f:
            f.write(json.dumps(got[(x, y)]) + "\n")
h2h = "".join(f"i{x} alone vs 3 x i{y}: {got[(x, y)]['margin']:+.2f} ± {got[(x, y)]['ci95']:.2f}\n"
              for x, y in ((last, BASE), (BASE, last)))
print(h2h, flush=True)

rows = {(r["iter"], r["foil"]): r["margin"] for r in map(json.loads, (BENCH / "run_curve.jsonl").read_text().splitlines())
        if r["run"] == "4p-cont" and r["deals"] == a.deals}
(BENCH / "cont-next-summary.txt").write_text(f"4p-cont to i{last}\n{curve}\n{h2h}")
msg = (f"4p-cont i{last}: vs 4p-b {rows[(last, '4p-b')]:+.1f} (was {rows[(BASE, '4p-b')]:+.1f}), "
       f"vs 4p-a {rows[(last, '4p-a')]:+.1f} (was {rows[(BASE, '4p-a')]:+.1f}), "
       f"vs i{BASE} {got[(last, BASE)]['margin']:+.1f}")
say(msg)
say("finished")
