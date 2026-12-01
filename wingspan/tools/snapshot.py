#!/usr/bin/env python3
"""One JSON snapshot of everything worth checking from a phone: benchmark
dataset generation, training runs, the experiment log and free disk.
Read-only; prints the JSON (or writes it with --out).

    python3 tools/snapshot.py [--out FILE]

The claude.ai status page renders this document (IMPROVEMENT-PLAN.md §4).
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "data"
RUNS = Path(os.environ["WINGSPAN_RUNS"]) if os.environ.get("WINGSPAN_RUNS") else DATA / "runs"
sys.path.insert(0, str(Path(__file__).resolve().parent))
import explog  # noqa: E402


def jload(p: Path):
    try:
        return json.loads(p.read_text())
    except (OSError, ValueError):
        return None


def alive(pid) -> bool:
    try:
        os.kill(int(pid), 0)
        return True
    except (OSError, TypeError, ValueError):
        return False


def bench() -> list[dict]:
    out = []
    for d in sorted((DATA / "bench").glob("*")):
        m = jload(d / "manifest.json")
        if not m:
            continue
        parts = {}
        for part, key in (("test", "test_games"), ("train", "train_games")):
            p = jload(d / part / "progress.json") or {}
            parts[part] = {"games": p.get("games", 0), "target": m.get(key), "per_hour": p.get("games_per_hour"),
                           "records": p.get("records", 0), "updated": p.get("updated")}
        done_games = sum(v["games"] for v in parts.values())
        total = sum((v["target"] or 0) for v in parts.values())
        rate = next((v["per_hour"] for v in (parts["train"], parts["test"]) if v["per_hour"]), None)
        latest = max((v["updated"] or 0) for v in parts.values())
        out.append({"name": d.name, "agent": m.get("agent"), "full_prob": m.get("full_prob"),
                    "commit": (m.get("commit") or "")[:10], "done": (d / "DONE").exists(),
                    "games": done_games, "target": total, "per_hour": rate,
                    "eta_h": round((total - done_games) / rate, 2) if rate and not (d / "DONE").exists() else 0,
                    "stale_s": round(time.time() - latest) if latest else None, "parts": parts})
    return out


def runs() -> list[dict]:
    out = []
    for d in sorted(RUNS.glob("*")):
        if not (d / "config.json").exists():
            continue
        st = jload(d / "status.json") or {}
        ledger = []
        try:
            ledger = [json.loads(l) for l in (d / "ledger.jsonl").read_text().splitlines() if l.strip()]
        except (OSError, ValueError):
            pass
        gens = []
        for r in ledger:
            an, gt = r.get("anchor") or {}, r.get("gate") or {}
            gens.append({"gen": r.get("gen"), "accepted": r.get("accepted"),
                         "anchor_win": an.get("win_share"), "anchor_ci": an.get("win_share_ci95"),
                         "anchor_pts": an.get("candidate_mean_score"), "gate_win": gt.get("win_share"),
                         "panel": r.get("panel"), "gate_mode": r.get("gate_mode"),
                         "sprt": ({k: r["sprt"].get(k) for k in ("accept", "decided_by", "blocks", "p0", "p1")}
                                  | {"llr": (r["sprt"].get("trace") or [{}])[-1].get("llr")}) if r.get("sprt") else None,
                         "commit": ((r.get("provenance") or {}).get("commit") or "")[:10] or None,
                         "dirty": bool((r.get("provenance") or {}).get("dirty"))})
        out.append({"name": d.name, "alive": alive(st.get("pid")), "state": st.get("state"),
                    "updated": st.get("updated"), "best": st.get("best"), "config": jload(d / "config.json"),
                    "alerts": st.get("alerts") or [], "generations": gens})
    return out


def snapshot() -> dict:
    du = shutil.disk_usage(ROOT)
    keep = ("id", "tier", "hypothesis", "flag", "baseline", "metric", "result", "ci", "n", "threshold",
            "decision", "note", "when", "commit", "candidate_mean_score", "table_mean_score", "win_share",
            "win_share_ci95", "agents")
    exps = [{k: r.get(k) for k in keep if k in r} for r in explog.rows()]
    for e in exps:
        if e.get("commit"):
            e["commit"] = e["commit"][:10]
    return {"updated": time.strftime("%Y-%m-%d %H:%M:%S"), "updated_unix": int(time.time()),
            "disk_free_gb": round(du.free / 1e9, 1), "bench": bench(), "runs": runs(), "experiments": exps}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--out")
    a = ap.parse_args()
    doc = json.dumps(snapshot(), indent=1)
    if a.out:
        tmp = Path(a.out + ".tmp")
        tmp.write_text(doc)
        os.replace(tmp, a.out)
    else:
        print(doc)
    return 0


if __name__ == "__main__":
    sys.exit(main())
