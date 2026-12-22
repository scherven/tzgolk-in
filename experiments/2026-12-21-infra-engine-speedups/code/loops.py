"""How often a logged game reaches the decision cap in a loop, and the state inside the one of FDN-1-1 #99."""
import glob, json, os, re, subprocess, sys
from pathlib import Path
E = Path(__file__).resolve().parent; n = tot = 0
for f in sorted(glob.glob(f"{E}/check2/runs/*-level1-old.out")):
    for l in open(f):
        m = re.search(r"#(\d+) .*issued (\d+)", l)
        if m:
            n += 1; tot += int(m[2])
            if int(m[2]) >= 2000: print(os.path.basename(f)[:7], "game", m[1], "decisions", m[2])
print("games", n, "decisions", tot)
d = E / "diff/loop"; d.mkdir(exist_ok=True)
subprocess.run([sys.executable, str(E / "one.py"), "old", "FDN-1-1", "99", str(d / "out"), "--hash", "1"], env={**os.environ, "BIN": "bin-dump", "MTG_DUMP": f"{d}:1000-1000"}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
s = json.load(open(glob.glob(f"{d}/*.json")[0])); o = s["objects"]
print("51:", o["51"]["name"], o["51"]["zone"], "|", json.dumps(s["waiting_for"])[:700])
print([v["name"] for v in o.values() if v["zone"] == "Battlefield" and v["name"] not in ("Island", "Forest", "Mountain", "Plains", "Swamp")])
