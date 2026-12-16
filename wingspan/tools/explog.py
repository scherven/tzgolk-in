#!/usr/bin/env python3
"""The experiment log (IMPROVEMENT-PLAN.md §2): one JSON line per experiment,
so every kept or dropped change has its hypothesis, baseline, metric, result,
confidence interval and pre-registered threshold on record.

    python3 tools/explog.py add --id I4-greedy-vs-random --tier 0 \\
        --hypothesis "..." --flag "agent greedy" --baseline random \\
        --metric "mean points" --result 54.6 --ci 0.5 --threshold "" --decision measured
    python3 tools/explog.py list

Every row also records the commit, whether src/ was dirty, and the release
binaries' sha256, so a result can be traced to the code that produced it.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# WINGSPAN_EXPLOG overrides the path (tests write to a scratch log).
LOG = Path(os.environ.get("WINGSPAN_EXPLOG", ROOT / "data" / "experiments" / "log.jsonl"))


def sha256(p: Path) -> str | None:
    try:
        h = hashlib.sha256()
        with p.open("rb") as f:
            for chunk in iter(lambda: f.read(1 << 20), b""):
                h.update(chunk)
        return h.hexdigest()
    except OSError:
        return None


def provenance() -> dict:
    """Commit, dirty files under src/ train/ tools/, and binary hashes."""
    def git(*a):
        try:
            # rstrip only: porcelain lines start with a status column that may be a space.
            return subprocess.run(["git", *a], cwd=ROOT, capture_output=True, text=True, check=True).stdout.rstrip("\n")
        except (OSError, subprocess.CalledProcessError):
            return None
    dirty = git("status", "--porcelain", "--", "src", "train", "tools")
    return {
        "commit": git("rev-parse", "HEAD"),
        "dirty": [l[3:] for l in dirty.splitlines()] if dirty else [],
        "bin_sha256": {b: sha256(ROOT / "target" / "release" / b) for b in ("selfplay", "arena")},
    }


def append(row: dict) -> None:
    LOG.parent.mkdir(parents=True, exist_ok=True)
    with LOG.open("a") as f:
        f.write(json.dumps(row) + "\n")
        f.flush()
        os.fsync(f.fileno())


def rows() -> list[dict]:
    out = []
    try:
        for line in LOG.read_text().splitlines():
            try:
                out.append(json.loads(line))
            except ValueError:
                pass
    except OSError:
        pass
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("add")
    for k in ("id", "tier", "hypothesis", "flag", "baseline", "metric", "result", "ci", "threshold", "decision", "n", "note"):
        a.add_argument(f"--{k}", default="")
    a.add_argument("--extra", default="{}", help="JSON object merged into the row")
    sub.add_parser("list")
    args = ap.parse_args()
    if args.cmd == "list":
        for r in rows():
            print(f"{r.get('when','')}  {r.get('id',''):<28} T{r.get('tier','')}  {r.get('metric','')}: "
                  f"{r.get('result','')} ±{r.get('ci','')}  [{r.get('decision','')}]")
        return 0
    row = {k: getattr(args, k) for k in ("id", "tier", "hypothesis", "flag", "baseline", "metric", "result", "ci",
                                          "threshold", "decision", "n", "note")}
    for k in ("result", "ci", "n"):
        try:
            row[k] = float(row[k]) if row[k] != "" else None
        except ValueError:
            pass
    row.update(json.loads(args.extra))
    row["when"] = time.strftime("%Y-%m-%d %H:%M:%S")
    row.update(provenance())
    append(row)
    print(f"logged {row['id']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
