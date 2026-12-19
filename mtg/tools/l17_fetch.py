#!/usr/bin/env python3
"""Fetch 17Lands public data for every draft set and reduce each to per-card
numbers (mtg/data.nosync/human/SET-gih.json: GIH WR, deck rate, ATA), then
delete the raw download (the disk is small). Sets already reduced are
skipped, so it resumes after a stop; a half-finished download is redone.

The set list comes from 17Lands' own dataset index
(https://www.17lands.com/api/public_datasets), saved by --index to
mtg/data.nosync/17lands/datasets.json. Raw files of KEEP sets are kept.

usage: python3.12 mtg/tools/l17_fetch.py [--sets A,B] [--min-free-gb 6]
"""
import argparse, json, shutil, subprocess, sys, time, urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
D = REPO / "mtg/data.nosync"
RAW = D / "17lands"
KEEP = {"FDN", "DSK", "KTK", "KHM"}
UA = {"User-Agent": "Mozilla/5.0 (research script)"}


def fetch(url: str, dest: Path):
    if dest.exists():
        return
    tmp = dest.with_name(dest.name + ".part")
    req = urllib.request.Request(url.replace(" ", "%20"), headers=UA)
    with urllib.request.urlopen(req, timeout=120) as r, open(tmp, "wb") as f:
        shutil.copyfileobj(r, f, 1 << 20)
    tmp.rename(dest)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--sets", help="comma list (default: every set in the index)")
    ap.add_argument("--min-free-gb", type=float, default=6.0)
    a = ap.parse_args()
    idx = json.loads((RAW / "datasets.json").read_text())
    sets = a.sets.split(",") if a.sets else sorted(idx)
    for s in sets:
        out = D / f"human/{s}-gih.json"
        if out.exists() and any("ata" in v for v in json.loads(out.read_text())["cards"].values()):
            print(f"{s}: done already", flush=True)
            continue
        free = shutil.disk_usage(D).free / 1e9
        if free < a.min_free_gb:
            sys.exit(f"stopping: only {free:.1f} GB free (need {a.min_free_gb})")
        ev = idx[s]["event"]
        g = RAW / f"game_data_public.{s}.{ev}.csv.gz"
        dr = RAW / f"draft_data_public.{s}.{ev}.csv.gz"
        t0 = time.time()
        try:
            fetch(idx[s]["game"], g)
            if idx[s].get("draft"):
                fetch(idx[s]["draft"], dr)
        except Exception as e:
            print(f"{s}: download failed: {e}", flush=True)
            continue
        mb = sum(p.stat().st_size for p in (g, dr) if p.exists()) / 1e6
        r = subprocess.run([sys.executable, str(REPO / "mtg/tools/l17_gih.py"), s, "--event", ev], capture_output=True, text=True)
        print(f"{s}: {mb:.0f} MB in {time.time() - t0:.0f}s; {(r.stdout or r.stderr).strip().splitlines()[-1:]}", flush=True)
        if r.returncode == 0 and s not in KEEP:
            g.unlink(missing_ok=True)
            dr.unlink(missing_ok=True)


if __name__ == "__main__":
    main()
