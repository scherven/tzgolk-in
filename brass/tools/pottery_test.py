#!/usr/bin/env python3
"""The Pottery restart test (selfplay/LEAGUE.md, "Pottery restart test").

    service.py start brass-pottery --log brass/data.nosync/bench/pottery-test.log -- \\
        /usr/local/bin/python3.12 brass/tools/pottery_test.py --wait brass-cont-day

1. Wait until the --wait service has stopped (three checks a minute apart, so
   a launchd crash restart doesn't count as stopped).
2. Snapshot 4p-cont's last state and net as inits/4p-cont-final.*.
3. Train two runs with Pottery starts and one control, in two stages
   (brass/ai/campaigns/pottery-s1.json, -s2.json). Stage 1 starts 15% of
   games with Pottery III just built, so the net learns to sell it. Stage 2
   adds starts where it can be built, or Pottery II has just gone.
4. Measure after each stage (stage 1: `route` only): `route` on held-out positions, `habits --fresh`, and matches
   against the control, both ways. Then print the pre-registered verdict.

Every step is skipped if its output exists, so it can be stopped (SIGTERM,
Ctrl-C) and started again at any point. --measure-only does step 4 alone.
"""
import argparse, json, os, shutil, signal, subprocess, sys, time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
D = Path("brass/data.nosync")
R = "brass/ai/target/release"
TEST, CONTROL = ["4p-pot-a", "4p-pot-b"], "4p-pot-control"
# Stage -> last iteration. Stage 2 starts from stage 1's weights.
STAGES = {1: 600, 2: 1400}
ITERS = [800, 900, 1000, 1100, 1200, 1300, 1400]  # of stage 2
BENCH = D / "bench"
stopping = False
child = None


def on_signal(sig, frame):
    global stopping
    stopping = True
    if child and child.poll() is None:
        child.send_signal(signal.SIGTERM)


def check_stop():
    if stopping:
        say("stopped; start again to resume")
        sys.exit(0)


def say(m):
    print(f"{time.strftime('%F %T')}  {m}", flush=True)


def run(cmd, **kw):
    global child
    check_stop()
    child = subprocess.Popen([str(c) for c in cmd], **kw)
    out, _ = child.communicate()
    check_stop()
    if child.returncode:
        sys.exit(f"failed ({child.returncode}): {' '.join(map(str, cmd))}")
    return out


def running(name):
    r = subprocess.run([sys.executable, "selfplay/tools/service.py", "status", name], capture_output=True, text=True)
    return ": running" in r.stdout


def wait_for(name):
    say(f"waiting for {name} to stop")
    idle = 0
    while idle < 3:
        idle = 0 if running(name) else idle + 1
        for _ in range(60):
            check_stop()
            time.sleep(1)
    say(f"{name} has stopped")


def copy(src, dst):
    tmp = dst.with_name(dst.name + ".tmp")
    shutil.copyfile(src, tmp)
    os.replace(tmp, dst)


def snapshot():
    st, net = D / "inits/4p-cont-final.state.pt", D / "inits/4p-cont-final.safetensors"
    if not st.exists():
        # The net goes first: the state's existence marks the pair complete.
        src = max((D / "runs/4p-cont/nets").glob("i*.safetensors"))
        copy(src, net)
        copy(D / "runs/4p-cont/state.pt", st)
        say(f"snapshot of 4p-cont ({src.stem})")


def net(run_, it, stage=2):
    return D / "runs" / f"{run_}-s{stage}" / "nets" / f"i{it:05d}.safetensors"


def lines(p):
    return [json.loads(x) for x in p.read_text().splitlines()] if p.exists() else []


def match(a, b, it, deals=4000):
    """1 seat of a vs 3 x b at iteration it."""
    out = BENCH / "pottery-matches.jsonl"
    for r in lines(out):
        if (r["a"], r["b"], r["iter"], r["deals"]) == (a, b, it, deals):
            return r
    o = run([f"{R}/brass-sp", "arena", "--a", f"net:{net(a, it)}", "--b", f"net:{net(b, it)}", "--deals", deals,
             "--players", 4, "--threads", 12, "--seed", 78, "--quiet"], stdout=subprocess.PIPE, text=True)
    j = json.loads(o)
    r = {"a": a, "b": b, "iter": it, "deals": deals, "margin": j["margin"], "ci95": j["margin_ci95"], "win": j["win"]}
    with open(out, "a") as f:
        f.write(json.dumps(r) + "\n")
    return r


def route(run_, it, stage=2):
    """cell -> route's line for that net on the held-out starts."""
    out = BENCH / f"route-{run_}-s{stage}-i{it:05d}.jsonl"
    if not out.exists():
        tmp = out.with_suffix(".tmp")
        tmp.unlink(missing_ok=True)
        run([f"{R}/route", "--net", net(run_, it, stage), "--starts", D / "starts/pottery-eval.jsonl", "--games", 4000,
             "--threads", 12, "--out", tmp], stdout=subprocess.DEVNULL)
        os.replace(tmp, out)
    return {r["cell"]: r for r in lines(out)}


def mean(x):
    return sum(x) / len(x)


def show_route(stage):
    runs, it = [*TEST, CONTROL], STAGES[stage]
    rt = {r: route(r, it, stage) for r in runs}
    print(f"\nHeld-out positions, stage {stage} i{it}: the followed seat's margin (VP), free / forced on the route")
    for c in rt[CONTROL]:
        print(f"  {c}")
        for r in runs:
            x = rt[r][c]
            print(f"    {r:15s} {x['free']:+7.2f} ±{x['free_ci']:.2f} / {x['forced']:+7.2f} ±{x['forced_ci']:.2f}"
                  f"   forced-free {x['diff']:+6.2f} ±{x['diff_ci']:.2f}   built {x['built']:.4f}   pottery VP {x['vp_pottery']:.2f}", flush=True)
    return rt


def measure():
    runs = [*TEST, CONTROL]
    for r in runs:
        if not net(r, ITERS[-1]).exists():
            sys.exit(f"{r} has no net at iteration {ITERS[-1]}")
    say("measuring")
    built = {}
    for r in runs:
        h = D / "habits" / f"{r}-s2-fresh.jsonl"
        run([f"{R}/habits", D / "runs" / f"{r}-s2", "--every", 100, "--games", 1000, "--fresh", "--out", h],
            stderr=subprocess.DEVNULL)
        by = {x["iter"]: x["habits"] for x in lines(h)}
        built[r] = mean([by[i]["pottery_III_plus"] for i in ITERS])
        print(f"\n{r}: whole normal games, per player-game\n  iter  pot I  II dev  III+   pot VP")
        for i in sorted(by):
            x = by[i]
            print(f"  {i:4d}  {x['pottery_I']:.3f}  {x['pottery_II_dev']:.3f}  {x['pottery_III_plus']:.4f}  {x['vp_pottery']:.2f}")
    rt = show_route(2)
    strength = {}
    print(f"\nMatches at i{ITERS[0]}-i{ITERS[-1]}, 4,000 deals each: 1 seat vs 3 (mean of {len(ITERS)} checkpoints)")
    for r in TEST:
        fw = mean([match(r, CONTROL, i)["margin"] for i in ITERS])
        bw = mean([match(CONTROL, r, i)["margin"] for i in ITERS])
        strength[r] = (fw - bw) / 2
        print(f"  {r} vs 3 x control {fw:+.2f}; control vs 3 x {r} {bw:+.2f}; strength {strength[r]:+.2f}")

    # The rule, set on 2026-12-14 before any run (LEAGUE.md).
    print("\nVerdict (rule set before the runs)")
    for r in TEST:
        sold = rt[r]["pottery_III_built"]["vp_pottery"] - rt[CONTROL]["pottery_III_built"]["vp_pottery"]
        pays = rt[r]["pottery_I_built"]
        print(f"  {r}: 1 learned to use III (pottery VP with III built, vs control {sold:+.2f}, needs +2): {'yes' if sold >= 2 else 'NO'}"
              f" | 2 route breaks even (forced-free from Pottery I built {pays['diff']:+.2f}, needs CI to reach 0): "
              f"{'yes' if pays['diff'] + pays['diff_ci'] >= 0 else 'NO'}"
              f" | 3 chosen in normal games ({built[r]:.4f} per player-game, needs 0.02): {'yes' if built[r] >= 0.02 else 'NO'}"
              f" | 4 strength {strength[r]:+.2f} (gain +0.5, loss -0.5)")
    say("done")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--wait")
    ap.add_argument("--measure-only", action="store_true")
    a = ap.parse_args()
    os.chdir(ROOT)
    signal.signal(signal.SIGTERM, on_signal)
    signal.signal(signal.SIGINT, on_signal)
    if not a.measure_only:
        if a.wait and not (D / "inits/4p-cont-final.state.pt").exists():
            wait_for(a.wait)
        snapshot()
        for stage, last in STAGES.items():
            if not all(net(r, last, stage).exists() for r in [*TEST, CONTROL]):
                say(f"training stage {stage}")
                run([sys.executable, "selfplay/tools/campaign.py", f"brass/ai/campaigns/pottery-s{stage}.json"])
            if not all(net(r, last, stage).exists() for r in [*TEST, CONTROL]):
                sys.exit(f"stage {stage} ended early")
            if stage == 1:
                show_route(1)
    measure()


if __name__ == "__main__":
    main()
