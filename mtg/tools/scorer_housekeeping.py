#!/usr/bin/env python3
"""Housekeeping beside scorer_gen.py and the part-time play run, as a
trainctl job (one row in the dashboard, stop/start like a training run).

usage: python3.12 mtg/tools/scorer_housekeeping.py GEN_DIR DECKS_OUT
       [--every-min 30] [--fit-at-hours 12] [--fit-offset-hours 0]
       [--gen-status RUN/status.json] [--C 0.01,0.1,1] [--job RUN_DIR]

Each pass:
1. DECKS_OUT <- the decks of every finished GEN_DIR batch (replaced
   atomically; a play run with MTG_HUMAN_DECKS=DECKS_OUT reads it at its
   next collect).
2. Once, when the generator has run --fit-at-hours (its job's elapsed_s,
   which skips pauses, plus --fit-offset-hours): scorer_fit.py on GEN_DIR
   for each --C, writing GEN_DIR/../fit-<name>-C<c>.json and .report.json.
   Done fits are not redone (their report file exists).
Then it sleeps --every-min and repeats.

--job RUN_DIR: writes RUN_DIR/ppo.pid and status.json, and stops at
RUN_DIR/STOP (at once: a pass is short and safe to repeat).
"""
import argparse, json, os, subprocess, sys, time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "selfplay/train"))
from model import replace_file  # noqa: E402  (os.replace, retried while Windows has the file open)


def write_atomic(path: Path, text: str):
    tmp = path.with_name(path.name + ".tmp")
    tmp.write_text(text, encoding="utf-8")
    replace_file(tmp, path)


def rebuild_decks(gen: Path, out: Path) -> str:
    batches = sorted(d for d in gen.glob("b*") if (d / "done").exists())
    text = "".join((d / "decks.jsonl").read_text(encoding="utf-8") for d in batches)
    write_atomic(out, text)
    return f"{len(batches)} batches, {text.count(chr(10))} decks"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("gen")
    ap.add_argument("decks_out")
    ap.add_argument("--every-min", type=float, default=30)
    ap.add_argument("--fit-at-hours", type=float, default=12)
    ap.add_argument("--fit-offset-hours", type=float, default=0, help="generator hours not in its job's elapsed_s")
    ap.add_argument("--gen-status", default=None, help="the generator job's status.json (for elapsed_s)")
    ap.add_argument("--C", default="0.01,0.1,1")
    ap.add_argument("--job", default=None)
    a = ap.parse_args()
    gen, decks = Path(a.gen), Path(a.decks_out)
    job = Path(a.job) if a.job else None
    name = gen.name.removeprefix("gen-")
    fits = [(c, gen.parent / f"fit-{name}-C{c}") for c in a.C.split(",")]
    if job:
        (job / "ppo.pid").write_text(str(os.getpid()))
    stop = lambda: job is not None and (job / "STOP").exists()
    passes, t0 = 0, time.time()

    def status(note):
        if job:
            write_atomic(job / "status.json", json.dumps({
                "run": job.name, "iter": passes, "iters": None, "elapsed_s": time.time() - t0,
                "sec_per_iter": a.every_min * 60, "eta_s": None, "updated": time.strftime("%F %T"), "note": note}))
        print(f"{time.strftime('%F %T')}  {note}", flush=True)

    while not stop():
        note = "decks: " + rebuild_decks(gen, decks)
        el = 0.0
        if a.gen_status and Path(a.gen_status).exists():
            try:
                el = json.loads(Path(a.gen_status).read_text()).get("elapsed_s") or 0.0
            except (ValueError, OSError):
                pass
        hours = el / 3600 + a.fit_offset_hours
        todo = [(c, p) for c, p in fits if not Path(f"{p}.report.json").exists()]
        if todo and hours >= a.fit_at_hours:
            for c, p in todo:
                if stop():
                    break
                status(f"fitting C {c} at {hours:.1f} h of generation")
                r = subprocess.run([sys.executable, "-W", "ignore", str(REPO / "mtg/tools/scorer_fit.py"), str(gen), "--C", c,
                                    "--out", f"{p}.json", "--report", f"{p}.report.json"], capture_output=True, text=True)
                print(r.stdout + r.stderr, flush=True)
            note += "; fits done" if not [1 for _, p in fits if not Path(f"{p}.report.json").exists()] else "; a fit failed"
        elif todo:
            note += f"; fit at {a.fit_at_hours} h of generation (now {hours:.1f} h)"
        else:
            note += "; fits done"
        passes += 1
        status(note)
        t_next = time.time() + a.every_min * 60
        while time.time() < t_next and not stop():
            time.sleep(5)
    status("stopped")


if __name__ == "__main__":
    main()
