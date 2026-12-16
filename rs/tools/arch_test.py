#!/usr/bin/env python3
"""The Architecture restart test (docs/ARCH-RESTART.md).

    service.py start tzolkin-arch --log rs/data.nosync/arch/test.log -- \\
        /usr/local/bin/python3.12 rs/tools/arch_test.py --wait brass-pottery

1. Wait until the --wait service has stopped (three checks a minute apart).
2. Race genm0004 with the evaluator's Architecture price repaired (+arch)
   against genm0004 as it is. No training: is the price alone the problem?
3. For each arm, self-play from genm0004, then train one net on those games:
     control   normal games
     starts    40% of games start where a seat has just reached Architecture
               1, 2 or 3
     both      the same, with the repaired price
4. Measure each net from held-out positions and in normal games against three
   control seats, then print the pre-registered verdict.

Every step is skipped if its output exists, so it can be stopped (SIGTERM,
Ctrl-C) and started again; at most one 500-game chunk is lost. Nothing is
written to data/net/ckpt, so the generation ladder never sees these nets.
--smoke DIR runs everything in DIR at toy size.
"""
import argparse, json, os, shutil, signal, subprocess, sys, time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ladder import Stat, find_python, is_real_safetensors

REPO = Path(__file__).resolve().parent.parent
SERVICE = REPO.parent / "selfplay/tools/service.py"
BASE = Path("data/net/ckpt/genm0004")
ARMS = {"control": (False, False), "starts": (True, False), "both": (True, True)}  # (starts, repaired price)
CELLS = ["arch1", "arch2", "arch3"]
EARLY = 17  # the last day that counts as early
stopping = False
child = None


class Full:
    games, chunk, steps, sims, play_sims, blocks, per_cell = 4000, 500, 2000, 2048, 512, 200, 300


class Smoke:
    games, chunk, steps, sims, play_sims, blocks, per_cell = 48, 24, 30, 32, 32, 6, 8


def on_signal(sig, frame):
    global stopping
    stopping = True
    if child and child.poll() is None:
        child.send_signal(signal.SIGINT)  # the one the Rust programs and train.py handle


def say(m):
    print(f"{time.strftime('%F %T')}  {m}", flush=True)


def check_stop():
    if stopping:
        say("stopped; start again to resume")
        sys.exit(0)


def run(cmd, log):
    global child
    check_stop()
    with open(log, "a") as f:
        child = subprocess.Popen([str(c) for c in cmd], stdout=f, stderr=f, env={**os.environ, "VECLIB_MAXIMUM_THREADS": "1"})
        child.wait()
    check_stop()
    if child.returncode:
        sys.exit(f"failed ({child.returncode}), see {log}: {' '.join(map(str, cmd))}")


def wait_for(name):
    say(f"waiting for {name} to stop")
    idle = 0
    while idle < 3:
        r = subprocess.run([sys.executable, SERVICE, "status", name], capture_output=True, text=True)
        # A failed status call is not evidence that it stopped.
        idle = idle + 1 if r.returncode == 0 and ": running" not in r.stdout else 0
        for _ in range(60):
            check_stop()
            time.sleep(1)
    say(f"{name} has stopped")


def spec(net, sims, repaired):
    return f"mcts:{sims}:{net}@0.5{'+arch' if repaired else ''}:cp=0.06,pri=eval"


class Test:
    def __init__(self, d, c):
        self.d, self.c = d, c
        for x in ["bin", "replay", "nets", "play"]:
            (d / x).mkdir(parents=True, exist_ok=True)
        for b in ["selfplay", "archplay"]:
            if not (d / "bin" / b).exists():  # pinned: a rebuild mid-test changes nothing
                tmp = d / "bin" / (b + ".tmp")
                shutil.copy2(REPO / "target/release" / b, tmp)
                os.replace(tmp, d / "bin" / b)

    def starts(self, kind):
        fs = [Path("data/arch") / f"{kind}-{c}.bin" for c in CELLS]
        for f in fs:
            if not f.exists():
                sys.exit(f"missing {f}: see docs/ARCH-RESTART.md for the archstarts commands")
        return ",".join(map(str, fs))

    def net(self, arm):
        return f"{BASE}.safetensors" if arm in ("base", "repaired") else self.d / "nets" / f"arch-{arm}.safetensors"

    def agent(self, arm):
        return spec(self.net(arm), self.c.play_sims, arm in ("repaired", "both"))

    def selfplay(self, arm):
        use_starts, repaired = ARMS[arm]
        out = self.d / "replay" / arm
        for k in range(self.c.games // self.c.chunk):
            if (out / f"c{k:02d}.done").exists():
                continue
            say(f"{arm}: self-play chunk {k + 1} of {self.c.games // self.c.chunk}")
            tmp = self.d / "replay" / f".{arm}-chunk"
            shutil.rmtree(tmp, ignore_errors=True)
            cmd = [self.d / "bin/selfplay", "--agent", spec(f"{BASE}.safetensors", self.c.sims, repaired), "--games", self.c.chunk,
                   "--concurrency", 24, "--out", tmp, "--gen", 4, "--seed", 20_000_000 + k * self.c.chunk, "--quiet"]
            if use_starts:
                cmd += ["--starts", self.starts("train"), "--start-prob", 0.4]
            run(cmd, self.d / f"{arm}.log")
            if json.loads((tmp / "manifest.json").read_text())["games"] != self.c.chunk:
                sys.exit(f"{arm}: chunk {k} is short; see {self.d / f'{arm}.log'}")
            out.mkdir(exist_ok=True)
            for f in out.glob(f"c{k:02d}-*"):
                f.unlink()  # left by a kill during this very move
            for f in sorted(tmp.glob("*.tzr")):
                os.replace(f, out / f"c{k:02d}-{f.name}")
            os.replace(tmp / "schema.json", out / "schema.json")
            (out / f"c{k:02d}.done").touch()

    def train(self, arm):
        if Path(self.net(arm)).exists():
            return
        say(f"{arm}: training")
        tmp = self.d / "nets/.pending"
        shutil.rmtree(tmp, ignore_errors=True)
        tmp.mkdir()
        log = self.d / f"{arm}.log"
        run([find_python("torch", "training"), "train/train.py", "--replay", self.d / "replay" / arm, "--out", tmp, "--gen", 5,
             "--name", f"arch-{arm}", "--steps", self.c.steps, "--size", "main", "--init", BASE], log)
        run([find_python("safetensors", "exporting"), "train/export.py", "--ckpt", tmp / f"arch-{arm}",
             "--out", tmp / f"arch-{arm}.safetensors"], log)
        if not is_real_safetensors(tmp / f"arch-{arm}.safetensors"):
            sys.exit(f"{arm}: export did not write a safetensors file")
        for f in sorted(tmp.iterdir(), key=lambda f: f.suffix == ".safetensors"):  # the net last: it marks the arm done
            os.replace(f, self.d / "nets" / f.name)

    def play(self, a, b, held=False):
        """archplay's lines for one seat of a against three of b."""
        out = self.d / "play" / f"{a}-vs-{b}{'-held' if held else ''}.jsonl"
        want = self.c.per_cell * len(CELLS) if held else self.c.blocks * 4
        rows = [json.loads(x) for x in out.read_text().splitlines() if x.endswith("}")] if out.exists() else []
        if len(rows) < want:
            say(f"playing {out.stem}: {len(rows)} of {want} games so far")
            how = ["--starts", self.starts("held"), "--per-cell", self.c.per_cell] if held else ["--blocks", self.c.blocks]
            run([self.d / "bin/archplay", "--candidate", self.agent(a), "--baseline", self.agent(b), "--out", out, *how], self.d / "play.log")
            rows = [json.loads(x) for x in out.read_text().splitlines()]
        assert len(rows) == want, f"{out}: {len(rows)} games, expected {want}"
        return rows

    def normal(self, a, b):
        """Strength (per deal, all four seats) and how often a's seat climbs the track."""
        rows = self.play(a, b)
        deals = {}
        for r in rows:
            deals.setdefault(r["i"], []).append(r["centred"])
        st = Stat.of([sum(x) / 4 for x in deals.values()])
        n = len(rows)
        early, any_ = sum(r["a3"] <= EARLY for r in rows) / n, sum(r["a3"] < 99 for r in rows) / n
        ref = sum(r["others3"] for r in rows) / (3 * n)
        print(f"  {a:9s} vs 3 x {b:8s} {st.mean:+6.2f} ±{st.ci:.2f}   win {sum(r['win'] for r in rows) / n:.1%}"
              f"   level 3 by day {EARLY} {early:.1%} (its opponents {ref:.1%}), at all {any_:.1%}   buildings {sum(r['builds'] for r in rows) / n:.1f}", flush=True)
        return st, early, ref

    def held(self, arms):
        """cell -> arm -> paired gain over control in the same seat and position."""
        rows = {a: {(r["cell"], r["i"]): r for r in self.play(a, "control", held=True)} for a in ["control", *arms]}
        res = {}
        print("\nHeld-out positions, the seat that had just reached the level: control's score minus the table mean, then the gain over it")
        for c in CELLS:
            ks = [k for k in rows["control"] if k[0] == f"held-{c}"]
            s = Stat.of([rows["control"][k]["centred"] for k in ks])
            line = f"  {c}: control {s.mean:+6.2f} ±{s.ci:.2f}, {sum(rows['control'][k]['builds'] for k in ks) / len(ks):.1f} buildings"
            for a in arms:
                res[c, a] = g = Stat.of([rows[a][k]["centred"] - rows["control"][k]["centred"] for k in ks])
                line += f" | {a} {g.mean:+6.2f} ±{g.ci:.2f}, {sum(rows[a][k]['builds'] for k in ks) / len(ks):.1f}"
            print(line, flush=True)
        return res


def grade(st):
    return "GAIN" if st.mean - st.ci > 0 else "LOSS" if st.mean + st.ci < 0 else "no clear difference"


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--wait")
    ap.add_argument("--smoke", type=Path)
    a = ap.parse_args()
    if a.smoke:
        a.smoke = a.smoke.resolve()
    os.chdir(REPO)
    signal.signal(signal.SIGTERM, on_signal)
    signal.signal(signal.SIGINT, on_signal)
    t = Test(a.smoke or Path("data/arch"), Smoke if a.smoke else Full)
    t.starts("train"), t.starts("held")
    waited = t.d / "waited"
    if a.wait and not waited.exists():
        wait_for(a.wait)
        waited.touch()

    say("stage 0: the repaired price, no training")
    res = {"repaired": t.normal("repaired", "base")}
    for arm in ARMS:
        t.selfplay(arm)
        t.train(arm)
    tests = ["starts", "both"]
    held = t.held(tests)
    print("\nNormal games")
    t.normal("repaired", "base")
    for arm in tests:
        res[arm] = t.normal(arm, "control")

    # The rule, set on 2026-12-14 before any run (docs/ARCH-RESTART.md).
    print("\nVerdict (rule set before the runs)")
    for arm, (st, early, ref) in res.items():
        one = ""
        if arm in tests:
            g = held["arch3", arm]
            one = f"1 uses level 3 better than control ({g.mean:+.2f} ±{g.ci:.2f}, needs +1 and clear of 0): {'yes' if g.mean >= 1 and g.mean > g.ci else 'NO'} | "
        print(f"  {arm}: {one}2 chosen early in normal games ({early:.1%} by day {EARLY}, needs 3% and twice its opponents' {ref:.1%}): {'yes' if early >= 0.03 and early >= 2 * ref else 'NO'}"
              f" | 3 strength {st.mean:+.2f} ±{st.ci:.2f}: {grade(st)}")
    say("done")


if __name__ == "__main__":
    main()
