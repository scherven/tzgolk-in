#!/usr/bin/env python3
"""Pottery follow-up, step A (selfplay/LEAGUE.md): is there more to get from
Pottery III? Search at play time is the oracle.

    service.py start brass-pottery-oracle --log brass/data.nosync/bench/pottery-oracle.log -- \\
        /usr/local/bin/python3.12 brass/tools/pottery_oracle.py --wait brass-cont-next

1. Wait until --wait has stopped (three checks a minute apart).
2. `route` on the 1,000 held-out positions per cell (starts/pottery-eval.jsonl),
   4p-cont-final in every seat, the followed seat played by: the plain net;
   search at 64 simulations; search at 256 (III just built only).
3. Print the table, what blocked unsold Pottery III, and the verdict by the
   rule written before the run.

Each measurement is a file in bench/pottery-oracle/, written when complete and
skipped when present, so SIGTERM / Ctrl-C and a restart lose at most the one
in progress.
"""
import argparse, json, os, signal, subprocess, sys, time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
D = Path("brass/data.nosync")
NET = D / "inits/4p-cont-final.safetensors"
OUT = D / "bench/pottery-oracle"
CELLS = "pottery_III_built,pottery_III_legal,pottery_I_built"
RUNS = {  # name -> (agent spec or None, cells)
    "net": (None, CELLS),
    "search64": (f"search:{NET}@sims=64", CELLS),
    "search256": (f"search:{NET}@sims=256", "pottery_III_built"),
}
stopping, child = False, None


def say(m):
    print(f"{time.strftime('%F %T')}  {m}", flush=True)


def on_signal(sig, frame):
    global stopping
    stopping = True
    if child and child.poll() is None:
        child.send_signal(signal.SIGTERM)


def check_stop():
    if stopping:
        say("stopped; start again to resume")
        sys.exit(0)


def running(name):
    r = subprocess.run([sys.executable, "selfplay/tools/service.py", "status", name], capture_output=True, text=True)
    return r.returncode != 0 or ": running" in r.stdout  # a failed check is not evidence it stopped


def measure(name, games, threads):
    out = OUT / f"{name}.jsonl"
    if out.exists():
        return
    agent, cells = RUNS[name]
    tmp = out.with_suffix(".tmp")
    tmp.unlink(missing_ok=True)
    cmd = ["brass/ai/target/release/route", "--net", NET, "--starts", D / "starts/pottery-eval.jsonl", "--games", games,
           "--threads", threads, "--cells", cells, "--out", tmp]
    if agent:
        cmd += ["--agent", agent]
    global child
    check_stop()
    say(f"measuring {name}")
    child = subprocess.Popen([str(c) for c in cmd])
    child.wait()
    check_stop()
    if child.returncode:
        sys.exit(f"route failed ({child.returncode}) for {name}")
    os.replace(tmp, out)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--wait")
    ap.add_argument("--games", type=int, default=1000)
    ap.add_argument("--threads", type=int, default=12)
    ap.add_argument("--out", default=str(D / "bench/pottery-oracle"))
    a = ap.parse_args()
    global OUT
    os.chdir(ROOT)
    OUT = Path(a.out)
    OUT.mkdir(parents=True, exist_ok=True)
    signal.signal(signal.SIGTERM, on_signal)
    signal.signal(signal.SIGINT, on_signal)
    if a.wait and not all((OUT / f"{n}.jsonl").exists() for n in RUNS):
        say(f"waiting for {a.wait} to stop")
        idle = 0
        while idle < 3:
            idle = 0 if running(a.wait) else idle + 1
            for _ in range(60):
                check_stop()
                time.sleep(1)
        say(f"{a.wait} has stopped")
    for name in RUNS:
        measure(name, a.games, a.threads)

    r = {n: {x["cell"]: x for x in map(json.loads, (OUT / f"{n}.jsonl").read_text().splitlines())} for n in RUNS}
    print(f"\n{a.games} games per cell, 4p-cont-final; the followed seat's margin (VP) and Pottery")
    print(f"{'cell':18} {'seat':10} {'free':>13} {'forced-free':>13} {'builds III':>10} {'pot VP':>7} {'III+ held':>9} {'sold':>6}"
          f" {'sellable':>8} | unsold at end: {'no link':>7} {'no beer':>7} {'sellable':>8}")
    for cell in CELLS.split(","):
        for n in RUNS:
            x = r[n].get(cell)
            if x:
                print(f"{cell:18} {n:10} {x['free']:+7.2f} ±{x['free_ci']:.2f} {x['diff']:+7.2f} ±{x['diff_ci']:.2f} {x['built']:10.4f}"
                      f" {x['vp_pottery']:7.2f} {x['has3']:9.3f} {x['sold3']:6.3f} {x['sellable3']:8.3f} |"
                      f" {'':15}{x['unsold_no_link']:7.3f} {x['unsold_no_beer']:7.3f} {x['unsold_sellable']:8.3f}")

    # The rule, written 2026-12-16 before any run (LEAGUE.md, "Pottery follow-up").
    b = "pottery_III_built"
    room = max(r["search64"][b]["vp_pottery"], r["search256"][b]["vp_pottery"]) - r["net"][b]["vp_pottery"]
    lg = r["search64"]["pottery_III_legal"]
    want = max(10 * r["net"]["pottery_III_legal"]["built"], 0.03)
    p1, p2, p3 = room >= 2, lg["diff"] >= -1, lg["built"] >= want
    print("\nVerdict (rule set before the run)")
    print(f"  1 room to sell: search's Pottery VP from III just built (best of 64 and 256) minus the net's {room:+.2f}, needs +2: {'yes' if p1 else 'NO'}")
    print(f"  2 worth building: search's forced - free from III legal {lg['diff']:+.2f}, needs -1 or better: {'yes' if p2 else 'NO'}")
    print(f"  3 search wants it: search builds III from III legal in {lg['built']:.4f} of games, needs {want:.4f}: {'yes' if p3 else 'NO'}")
    reading = ("a blind spot: search finds a line the net doesn't (go to step B)" if p1 and p2 else
               "III can be sold, but building it still costs more than it returns: weak, through cost" if p1 else
               "contradictory: check the blocker counts before deciding" if p2 else
               "even search gets little from Pottery III here: treat it as weak in this field")
    print(f"  Reading: {reading}")
    say("done")


if __name__ == "__main__":
    main()
