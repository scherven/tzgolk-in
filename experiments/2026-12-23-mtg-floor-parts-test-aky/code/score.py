"""Score the floor-parts test: python score.py [JOB=fq-lab]. Reads results/*.jsonl and the runs' logs and notes."""
import collections, json, math, sys
from pathlib import Path
REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "mtg/tools"))
import model_tests as mt
RUNS = REPO / "mtg/data.nosync/runs"
job = RUNS / (sys.argv[1] if len(sys.argv) > 1 else "fq-lab")
res = job / "results"
ARMS = "AFVNLOT"


def pool(name):
    rs = [(s, mt.read(res / f"{name}-s{s}.jsonl")) for s in (1, 2, 3)]
    rs = [(s, r) for s, r in rs if r and r["deals"] >= 100]
    if not rs:
        return None
    w = sum(r["win"] for _, r in rs) / len(rs)
    se = math.sqrt(sum(r["se"] ** 2 for _, r in rs)) / len(rs)
    return {"win": w, "se": se, "seeds": {s: (round(r["win"], 4), round(r["se"], 4), r["deals"], round(r["drawn"], 4)) for s, r in rs}}


out = {}
print("match           pooled win  s.e.   by seed (win, s.e., deals, drawn)")
for pat in [f"{a}-vs-B" for a in ARMS] + ["Bfloor-vs-B"] + [f"{a}-vs-heur" for a in "B" + ARMS]:
    p = pool(pat)
    if p:
        out[pat] = p
        print(f"{pat:15s} {p['win']:.4f}     {p['se']:.4f} {p['seeds']}")
a = out.get("A-vs-B")
print("\ndifference from the whole floor (arm minus A, both against B), over the seeds both have")
for arm in ARMS[1:]:
    x = out.get(f"{arm}-vs-B")
    if not x:
        continue
    ss = [s for s in x["seeds"] if s in a["seeds"]]
    d = sum(x["seeds"][s][0] - a["seeds"][s][0] for s in ss) / len(ss)
    se = math.sqrt(sum(x["seeds"][s][1] ** 2 + a["seeds"][s][1] ** 2 for s in ss)) / len(ss)
    out[f"{arm}-minus-A"] = {"diff": d, "se": se, "seeds": ss}
    print(f"{arm}: {d:+.4f} (s.e. {se:.4f}; seeds {ss}){'  <- differs' if abs(d) > 2 * se else ''}")

print("\nruns: updates, s/update (second half), games, notes by kind, worst parity")
runs = {}
for r in sorted(RUNS.glob("fq-[abfvnlot][123]*")):
    if not (r / "log.jsonl").exists():
        continue
    rows = mt.log_rows(r)
    kinds = collections.Counter()
    counted = 0
    for f in sorted((r / "notes").glob("*.jsonl")):
        for line in f.read_text().splitlines():
            n = json.loads(line)
            kinds[n["kind"]] += 1
            if n["kind"] == "unforeseen" and (n.get("questions") or n.get("bad_answers")):
                counted += 1
    half = rows[len(rows) // 2:]
    games = sum(x["games"] for x in rows)
    runs[r.name] = {"updates": len(rows), "s_per_update": round(sum(x["collect_s"] + x["update_s"] for x in half) / len(half), 1), "games": games,
                    "notes": dict(kinds), "unforeseen_counted": counted, "parity": max(x.get("parity_max_abs", 0) for x in rows)}
    print(r.name, runs[r.name])
out["runs"] = runs

print("\nadvice the net went against, last 10 updates of the whole-floor runs: times a game it applied, share of those the net took the advised-against option")
fl = collections.defaultdict(list)
for s in (1, 2, 3):
    for row in mt.log_rows(RUNS / f"fq-a{s}")[-10:]:
        for k, v in row.get("flags", {}).items():
            fl[k].append((v["per_game"], v["taken"]))
out["flags_A"] = {k: (round(sum(x for x, _ in v) / len(v), 3), round(sum(y for _, y in v) / len(v), 3)) for k, v in fl.items()}
for k, v in out["flags_A"].items():
    print(f"  {k:28s} {v[0]:7.3f} {v[1]:.3f}")
print("\ndecisions a game and entropy by kind, last 10 updates, mean over seeds")
for arm in "ab":
    kk = collections.defaultdict(list)
    for s in (1, 2, 3):
        for row in mt.log_rows(RUNS / f"fq-{arm}{s}")[-10:]:
            for k, v in row["kinds"].items():
                kk[k].append((v["per_game"], v["ent"]))
            kk["all"].append((row["dec_per_game"], 0))
    out[f"kinds_{arm}"] = {k: (round(sum(x for x, _ in v) / len(v), 2), round(sum(y for _, y in v) / len(v), 3)) for k, v in kk.items()}
    print(arm, out[f"kinds_{arm}"])
Path(__file__).resolve().parents[1].joinpath("results/score.json").write_text(json.dumps(out, indent=1))
