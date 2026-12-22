import json, os, time, urllib.request
T = json.load(open(os.path.expanduser("~/.trainctl.json")))["token"]
def get(p):
    return json.load(urllib.request.urlopen(urllib.request.Request("http://127.0.0.1:8765" + p, headers={"X-Token": T}), timeout=30))
t0 = time.time()
while time.time() - t0 < 1500:
    rows = get("/api/log?machine=pc&run=fdn-play-gena&since=0")[-3:]
    hits = [r for r in rows if any("mac" in k or k == "by_machine" for k in r) or "helper" in json.dumps(r)]
    jobs = [m.get("jobs") for m in get("/api/cluster") if m.get("name") == "mac"]
    if hits or "helping" in json.dumps(jobs):
        print(time.strftime("%T"), json.dumps(jobs)[:400]); print([{k: v for k, v in r.items() if k in ("iter", "collect_s", "update_s", "games_per_s") or "mac" in k or "machine" in k} for r in rows]); break
    time.sleep(30)
else:
    print("no sign of the Mac helping after 25 min; last rows:", [{k: r.get(k) for k in ("iter", "collect_s")} for r in rows])
