#!/usr/bin/env python3
"""Thin saved nets in every run: keep one per --every iterations and anything still referenced.

    thin_nets.py RUNS_DIR [--every 100] [--recent 200] [--delete]

Without --delete it only reports. Kept in each RUNS_DIR/*/nets/:
- iterations divisible by --every, and the newest net;
- ppo.py's panel nets (10, 30, 100, 300, 1000, 3000, 10000);
- the last --recent iterations of a run whose newest net is under an hour old
  (still training: its collector may be loading one);
- any iteration number "iNNN" named in the docs, tools, campaigns, league
  files or bench results (kept in every run; over-keeping is harmless).
Deletion is permanent.
"""
import argparse, re, time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PANEL = {10, 30, 100, 300, 1000, 3000, 10000}
ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
ap.add_argument("runs_dir")
ap.add_argument("--every", type=int, default=100)
ap.add_argument("--recent", type=int, default=200)
ap.add_argument("--delete", action="store_true")
a = ap.parse_args()
runs_dir = (ROOT / a.runs_dir).resolve()
data = runs_dir.parent

named = set()
texts = [*ROOT.glob("selfplay/**/*.md"), *ROOT.glob("selfplay/**/*.py"), *ROOT.glob("*/tools/*.py"), *ROOT.glob("*/ai/campaigns/*.json"),
         *ROOT.glob("*/docs/*.md"), *data.glob("inits/**/*.json*"), *data.glob("bench/**/*.json*"), *runs_dir.glob("*/league*.json"),
         *runs_dir.glob("*/spec.json"), *ROOT.glob("*.md")]
for f in texts:
    if f.is_file() and f.stat().st_size < 50_000_000:
        named |= {int(x) for x in re.findall(r"\bi0*(\d{1,6})\b", f.read_text(errors="ignore"))}
        named |= {int(x) for x in re.findall(r'"iter": (\d+)', f.read_text(errors="ignore"))}

tot_n = tot_b = 0
for nets in sorted(runs_dir.glob("*/nets")):
    files = {int(p.stem[1:]): p for p in nets.glob("i*.safetensors") if p.stem[1:].isdigit()}
    if not files:
        continue
    last = max(files)
    live = time.time() - files[last].stat().st_mtime < 3600
    keep = {i for i in files if i % a.every == 0 or i == last or i in PANEL or i in named or (live and i > last - a.recent)}
    gone = [files[i] for i in sorted(files) if i not in keep]
    b = sum(p.stat().st_size for p in gone)
    tot_n += len(gone)
    tot_b += b
    print(f"{nets.parent.name:28s} {len(files):5d} nets, keep {len(keep):4d}, remove {len(gone):5d} ({b / 1e9:5.2f} GB){'  [training]' if live else ''}")
    if a.delete:
        for p in gone:
            assert p.parent == nets and p.suffix == ".safetensors"
            p.unlink()
print(f"{'deleted' if a.delete else 'would delete'} {tot_n} nets, {tot_b / 1e9:.1f} GB")
