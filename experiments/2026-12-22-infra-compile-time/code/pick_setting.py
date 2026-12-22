#!/usr/bin/env python3.12
"""Applies rule 1 of the record to steps.jsonl and speed.jsonl, prints the table, and writes the build setting for the engine check.

  pick_setting.py [--write]     --write: also setting.json for the engine check, and lift its hold on OLD

Changes no default of ours: that is done by hand after a look at the table. If no setting passes, the engine check (which only needs the same setting for
both engines) takes the one with the shortest rebuild after an engine change, and says so.
"""
import json, sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from compile_bench import OUT, REPO, VARIANTS

E = REPO / "mtg/data.nosync/lab/perfws/e149"
rows = [json.loads(l) for l in open(OUT / "steps.jsonl")]
wall = {(r["variant"], r["step"]): r for r in rows if r["rc"] == 0}
sp = [json.loads(l) for l in open(OUT / "speed.jsonl")] if (OUT / "speed.jsonl").exists() else []
start = {(r["variant"], r["work"]): r["cycles"] for r in sp if r["round"] == "start"}
runs = {(r["variant"], r["work"], r["round"], r["games"]): r for r in sp if r["round"] != "start"}


def speed(v, w):
    """(cycles per game against release, same games?) over the rounds both played; None without a common round."""
    ks = [k for k in runs if k[0] == v and k[1] == w and ("release", *k[1:]) in runs]
    if not ks:
        return None, None
    net = lambda n: sum(runs[(n, *k[1:])]["cycles"] - start[(n, w)] for k in ks)
    return net(v) / net("release"), all(runs[k]["sha"] == runs[("release", *k[1:])]["sha"] for k in ks)


out = []
for v in VARIANTS:
    c, o, e = (wall.get((v, k)) for k in ("cold", "edit-ours", "edit-engine"))
    if v == "release" and c:
        print(f"release        cold {c['wall']:6.0f} s ({c['cpu']:6.0f} CPU, {c['rustc_gb']:4.1f} GB, -j {c['jobs']})")
        continue
    if v == "nolto" and c and not e:   # timed cold only so far
        e = {"wall": float("inf"), "cpu": float("inf"), "jobs": c["jobs"]}
    if not (c and e):
        print(f"{v:14s} incomplete: " + ", ".join(k for k in ("cold", "edit-ours", "edit-engine") if (v, k) not in wall))
        continue
    (play, same), (draft, same2) = speed(v, "play"), speed(v, "draft")
    # Release needs -j 4 to fit in memory, so its wall time is not comparable with the others' -j 8: CPU decides then.
    cuts = [1 - x[u] / b[u] for x, b in ((c, wall.get(("release", "cold"))), (e, wall.get(("release", "edit-engine")))) if b
            for u in (("wall",) if x["jobs"] == b["jobs"] else ("cpu",))]
    cut = max(cuts, default=None)
    ok = bool(v != "release" and same and same2 and play <= 1.03 and draft <= 1.03 and cut is not None and cut >= 0.25)
    out.append((v, e["wall"], ok, bool(same and same2 and play <= 1.08 and draft <= 1.08)))
    f = lambda x: "  -  " if x is None else f"{x:5.3f}"
    print(f"{v:14s} cold {c['wall']:6.0f} s ({c['cpu']:6.0f} CPU, {c['rustc_gb']:4.1f} GB, -j {c['jobs']})  ours {o['wall'] if o else 0:5.0f} s  engine {e['wall']:5.0f} s  "
          f"play {f(play)}  draft {f(draft)}  same games {same}/{same2}  {'passes' if ok else ''}")
good = [x for x in out if x[2]]
pool = good or [x for x in out if x[3] and x[0] != "release"]
if not pool:
    sys.exit("nothing to choose from")
win = min(pool, key=lambda x: x[1])[0]
print(f"\n{win}: " + ("passes rule 1 with the shortest rebuild after an engine change" if good else "NO setting passes rule 1; the best for development by rule 2 (at most 8% slower)"))
if "--write" in sys.argv:
    profile, env, more = (*VARIANTS[win], [])[:3]
    tmp = E / "setting.tmp"
    tmp.write_text(json.dumps({"name": win, "profile": profile, "env": env, "args": more}))
    tmp.replace(E / "setting.json")
    (E / "HOLD-old").unlink(missing_ok=True)
    print("engine check: setting.json written")
