import json, os, time, urllib.request
from pathlib import Path
R = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in")
T = json.load(open(os.path.expanduser("~/.trainctl.json")))["token"]
def get(p):
    return json.load(urllib.request.urlopen(urllib.request.Request("http://127.0.0.1:8765" + p, headers={"X-Token": T}), timeout=30))
print(time.strftime("%F %T"))
for m in get("/api/cluster"):
    lv = m.get("live") or {}
    print("##", m.get("name"), {k: lv.get(k) for k in ("cpu", "gpu", "mem_gb", "mem_total_gb", "swap_gb")}, "code", m.get("code"), m.get("error"))
    for r in m.get("runs", []):
        if r.get("running"):
            print("  ", r["run"], r.get("iter"), "/", r.get("iters"), "s/it", r.get("sec_per_iter"), "updated", r.get("updated"))
print("gena log:")
for r in get("/api/log?machine=pc&run=fdn-play-gena&since=0")[-6:]:
    print(" ", r["iter"], " ".join(f"{k}={r[k]:.3g}" for k in ("mean_score", "critic_ev", "critic_ev_hold", "ent_act", "kl", "clip", "parity_max_abs", "games_per_s") if isinstance(r.get(k), (int, float))))
print("gena evals:", get("/api/evals?machine=pc&run=fdn-play-gena"))
for k in ("scorer-gen-a", "scorer-housekeeping"):
    try:
        print(k, "log:", get(f"/api/log?machine=pc&run={k}&since=0")[-3:])
    except Exception as e:
        print(k, e)
for a in sorted((R / "mtg/data.nosync/search-eval").iterdir()):
    if a.is_dir():
        f = a / "result.json"
        if f.exists():
            r = json.loads(f.read_text()); print(a.name, {k: r.get(k) for k in ("predicted_margin", "arm_win", "ci95")})
        else:
            print(a.name, "unfinished:", sorted(p.name for p in a.iterdir())[:12])
log = R / "mtg/data.nosync/runs/mac-search-eval/arms.log"
print("arms.log tail:", log.read_text()[-700:] if log.exists() else None)
