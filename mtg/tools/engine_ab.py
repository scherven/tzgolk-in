#!/usr/bin/env python3.12
"""Compare two builds of mtg-play: do they play the same games, and how much CPU does each need?

  engine_ab.py same OLD NEW --dir DIR [--set FDN --net NET --decks FILE] [--games 40] [--seeds 1,2]
      Both builds play the same self-play games (`collect`, one thread) and every record file has to be
      equal byte for byte: the legal lists, the net's inputs and the choices at every decision. One
      missing, extra or moved option anywhere changes a file. Two things differ even between two runs of
      one build, because the encoder walks a randomly ordered hash map: the order of a decision's sparse
      ids (sp, hsp: compared as sorted lists) and with it the last digits of logp (up to 1.3e-4 in
      18 runs of 100 games of one build against itself; compared to 1e-3).
      The records of a build are kept in DIR, so a stopped run goes on where it was.

  engine_ab.py speed NAME=BIN NAME=BIN ... --log GAMES.bin.zst [--log ...] [--reps 4] --out RUNS.jsonl
      Replays logged games (`replay-check`, one thread) with each build in turn, order reversed every
      other time, and reports instructions, cycles and user seconds as a ratio to the first build, with
      a 95% interval over the (log, repeat) pairs. Give the first build twice under two names (an A/A
      pair) to see how far two equal builds differ on a busy machine. --cmd collect times self-play
      with the net instead. Each run is one line in RUNS.jsonl; runs already there are not repeated.

Instructions hardly depend on what else the machine does; cycles do a little; seconds do a lot.
Ctrl-C / SIGTERM stop the running child and keep everything finished so far."""
import argparse, json, math, os, re, shutil, signal, statistics, subprocess, sys

import numpy as np

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
child = None


def stop(*_):
    if child and child.poll() is None:
        child.terminate()
    sys.exit(130)


def env_for(a):
    e = dict(os.environ, MTG_FORMAT=f"set:{a.set}", MTG_HUMAN_DECKS=a.decks, MTG_PHASE=a.phase)
    e.setdefault("MTG_CHECK_TARGETS", "1" if a.check_targets else "0")
    e.setdefault("MTG_MAX_GAME_SECS", "1000")  # no game may end by the clock: the faster build would play on
    return e


def run(cmd, env):
    """Run under /usr/bin/time -l, niced; returns (rc, output, {instructions, cycles, user})."""
    global child
    child = subprocess.Popen(["/usr/bin/time", "-l", "nice", "-n", "10", *cmd], env=env, text=True,
                             stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    out, _ = child.communicate()
    num = lambda pat: float((re.search(pat, out) or [0, "nan"])[1])
    return child.returncode, out, {"ins": num(r"(\d+)\s+instructions retired"), "cyc": num(r"(\d+)\s+cycles elapsed"),
                                   "user": num(r"([\d.]+) user")}


def collect(binary, a, seed, out):
    return [binary, "collect", "--net", a.net, "--out", out, "--games", str(a.games), "--threads", "1",
            "--lanes", "16", "--seed", str(seed), *a.extra.split()]


def files(d):
    return sorted(os.path.relpath(os.path.join(r, f), d) for r, _, fs in os.walk(d) for f in fs
                  if f.split(".")[-1] in ("u8", "u16", "u32", "f32", "zst"))


def equal(a, b, f):
    """Is record file `f` the same in both folders (see the module docstring for sp, hsp and logp)?"""
    x, y = open(f"{a}/{f}", "rb").read(), open(f"{b}/{f}", "rb").read()
    if x == y:
        return True
    if len(x) != len(y):
        return False
    name = os.path.basename(f)
    if name in ("sp.u32", "hsp.u32"):
        n = np.fromfile(f"{a}/{os.path.dirname(f)}/n{name[:-4]}.u16", np.uint16)
        if n.tobytes() != open(f"{b}/{os.path.dirname(f)}/n{name[:-4]}.u16", "rb").read():
            return False
        row = np.repeat(np.arange(len(n)), n)
        x, y = np.frombuffer(x, np.uint32), np.frombuffer(y, np.uint32)
        return len(row) == len(x) and np.array_equal(x[np.lexsort((x, row))], y[np.lexsort((y, row))])
    if name == "logp.f32":
        return bool(np.nanmax(np.abs(np.frombuffer(x, np.float32) - np.frombuffer(y, np.float32))) < 1e-3)
    return False


def same(a):
    bad = 0
    for seed in map(int, a.seeds.split(",")):
        dirs, use = [], []
        for tag, b in (("old", a.bins[0]), ("new", a.bins[1])):
            d = os.path.join(a.dir, f"{a.set}-{os.path.basename(a.net).split('.')[0]}-{seed}-{a.games}-{tag}-{os.path.basename(b)}")
            if not os.path.exists(f"{d}/ok"):
                shutil.rmtree(d, ignore_errors=True)
                rc, out, u = run(collect(b, a, seed, d), env_for(a))
                if rc != 0:
                    sys.exit(f"{b} failed (rc {rc}):\n{out[-3000:]}")
                json.dump(u, open(f"{d}/ok", "w"))
            dirs.append(d)
            use.append(json.load(open(f"{d}/ok")))
        A, B = files(dirs[0]), files(dirs[1])
        diff = sorted(set(A) ^ set(B)) + [f for f in A if f in set(B) and not equal(*dirs, f)]
        n = sum(os.path.getsize(f"{dirs[0]}/{f}") // 2 for f in A if f.endswith("/act.u16"))
        print(f"{a.set} seed {seed}: {a.games} games, {n} decisions, {len(A)} files: "
              + ("EQUAL" if not diff else f"DIFFERENT in {', '.join(diff[:8])}")
              + f"   instructions x{use[1]['ins'] / use[0]['ins']:.4f} cycles x{use[1]['cyc'] / use[0]['cyc']:.4f}", flush=True)
        bad += bool(diff)
    sys.exit(1 if bad else 0)


def interval(x):
    m = statistics.fmean(x)
    if len(x) < 2:
        return m, float("nan")
    t = {1: 12.71, 2: 4.30, 3: 3.18, 4: 2.78, 5: 2.57, 6: 2.45, 7: 2.36, 8: 2.31, 9: 2.26, 10: 2.23}.get(len(x) - 1, 2.0)
    return m, t * statistics.stdev(x) / math.sqrt(len(x))


def speed(a):
    bins = [b.split("=", 1) for b in a.bins]
    logs = a.log or [f"seed{s}" for s in a.seeds.split(",")]
    done = {}
    if os.path.exists(a.out):
        for l in open(a.out):
            r = json.loads(l)
            done[r["name"], r["bin"], r["log"], r["rep"]] = r
    for rep in range(a.reps):
        for i, log in enumerate(logs):
            for name, b in (bins if (rep + i) % 2 == 0 else bins[::-1]):
                if (name, b, log, rep) in done:
                    continue
                if a.cmd == "collect":
                    d = f"{a.out}.tmp"
                    shutil.rmtree(d, ignore_errors=True)
                    cmd = collect(b, a, int(log[4:]), d)
                else:
                    cmd = [b, a.cmd, "--log", log]
                rc, out, u = run(cmd, env_for(a))
                tail = [l for l in out.splitlines() if "mismatch" in l or "error" in l.lower()][-1:] or [""]
                if rc != 0 and not tail[0]:
                    sys.exit(f"{b} failed (rc {rc}):\n{out[-3000:]}")
                r = dict(name=name, bin=b, log=log, rep=rep, note=tail[0].strip()[:160], rc=rc, **u)
                done[name, b, log, rep] = r
                with open(a.out, "a") as f:
                    f.write(json.dumps(r) + "\n")
                print(f"{name:>8} {os.path.basename(log):>18} #{rep} {u['ins'] / 1e9:8.2f}G ins {u['cyc'] / 1e9:8.2f}G cyc {u['user']:7.2f}s  {r['note']}", flush=True)
    base = bins[0]
    print(f"\n{'build':>10} {'n':>3}   instructions        cycles              user time      (ratio to {base[0]}, 95% interval)")
    for name, b in bins:
        rows = [(done[name, b, l, r], done[base[0], base[1], l, r]) for l in logs for r in range(a.reps)]
        cells = []
        for k in ("ins", "cyc", "user"):
            m, w = interval([x[k] / y[k] for x, y in rows])
            cells.append(f"{m:.4f} +- {w:.4f}")
        print(f"{name:>10} {len(rows):>3}   " + "    ".join(cells))


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("mode", choices=["same", "speed"])
    p.add_argument("bins", nargs="+")
    p.add_argument("--set", default="FDN")
    p.add_argument("--decks", default=f"{REPO}/mtg/data.nosync/runs/bridge/decks/current.jsonl")
    p.add_argument("--net", default=f"{REPO}/mtg/data.nosync/runs/bridge-play/nets/i01960.safetensors")
    p.add_argument("--phase", default=f"{REPO}/mtg/phase.nosync", help="where the card data is read (client/public/*.json)")
    p.add_argument("--games", type=int, default=40)
    p.add_argument("--seeds", default="1")
    p.add_argument("--extra", default="", help="more options for `collect`, in one string")
    p.add_argument("--check-targets", action="store_true", help="MTG_CHECK_TARGETS=1 (logs of older builds need it)")
    p.add_argument("--dir", default="engine_ab")
    p.add_argument("--log", action="append")
    p.add_argument("--cmd", default="replay-check", choices=["replay-check", "collect"])
    p.add_argument("--reps", type=int, default=4)
    p.add_argument("--out", default="engine_ab.jsonl")
    a = p.parse_args()
    signal.signal(signal.SIGINT, stop)
    signal.signal(signal.SIGTERM, stop)
    (same if a.mode == "same" else speed)(a)


if __name__ == "__main__":
    main()
