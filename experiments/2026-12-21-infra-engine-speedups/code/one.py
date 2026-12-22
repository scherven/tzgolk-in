"""Run a kept program's `perf` on one game of the check's logs, with the check's environment. usage: one.py PROGRAM LOG(DSK-1-5) GAME OUT ARGS..."""
import argparse, os, subprocess, sys
from pathlib import Path
E = Path(__file__).resolve().parent; REPO = next(p for p in E.parents if (p / "mtg/tools/engine_check.py").is_file())
sys.path.insert(0, str(REPO / "mtg/tools")); sys.dont_write_bytecode = True
import engine_check as ec
prog, log, game, out = sys.argv[1:5]
class C(ec.Check):
    def __init__(s): s.a = argparse.Namespace(data=None, cards=str(E / "cards")); s.data = None; s.phase, s.cards = ec.card_files(s.a)
s, m, k = log.split("-"); env = C().env(s, int(k)); env.update({k: v for k, v in os.environ.items() if k in ("PHASE_PAYMENT_PLAN_AUDIT", "MTG_DISPLAYED", "RUST_BACKTRACE", "MTG_DUMP")})
with open(out, "w") as f:
    sys.exit(subprocess.run([str(E / os.environ.get("BIN", "bin-checked") / prog), "perf", "--log", str(E / f"check/runs/play-{log}-old.out/games-00.bin.zst"), "--skip", game, "--max", "1", "--threads", "1", *sys.argv[5:]], env=env, stdout=f, stderr=subprocess.STDOUT).returncode)
