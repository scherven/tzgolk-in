"""OLD against NEW in --mode cancel over the logs of check2 (seeds 1 to 3, all sets and modes, the first 40 games of each): whole state and view, 20 decisions after each cancel."""
import os, re, subprocess, sys, json
from pathlib import Path
E = Path(__file__).resolve().parent; REPO = next(p for p in E.parents if (p / "mtg/tools/engine_check.py").is_file())
sys.path.insert(0, str(REPO / "mtg/tools")); sys.dont_write_bytecode = True
import argparse, engine_check as ec
class C(ec.Check):
    def __init__(s): s.a = argparse.Namespace(data=None, cards=str(E / "cards")); s.data = None; s.phase, s.cards = ec.card_files(s.a)
c = C(); O = E / "cancel2"; O.mkdir(exist_ok=True); tot = [0, 0, 0, 0, 0]; bad = 0
for s, m, k in [l for l in ec.LOGS if l[2] <= 3]:
    f = {}
    for b in ("old", "new"):
        f[b] = O / f"{s}-{m}-{k}-{b}.out"
        if f[b].exists(): continue
        with open(f"{f[b]}.log", "w") as g:
            r = subprocess.run([str(E / "bin-cancel" / b), "perf", "--log", str(E / f"check2/runs/play-{s}-{m}-{k}-old.out/games-00.bin.zst"), "--mode", "cancel", "--hash", "2", "--depth", "20", "--max", "40", "--threads", "10", "--out", f"{f[b]}.part"], env=c.env(s, k), stdout=g, stderr=subprocess.STDOUT, timeout=300)
        if r.returncode: sys.exit(f"{f[b]}: exit code {r.returncode}")
        os.replace(f"{f[b]}.part", f[b])
    d, facts = ec.compare_prints(f["old"], f["new"], ec.SCREEN)
    n = [list(map(int, x)) for x in re.findall(r"CANCELS deal \d+ (\d+) accepted (\d+) with-screen-fields (\d+)", Path(f"{f['old']}.log").read_text())]
    t = [sum(x[i] for x in n) for i in range(3)]; tot = [a + b for a, b in zip(tot, (*t, facts["games"], facts["decisions"]))]; bad += len(d)
    print(f"{s}-{m}-{k}: {'equal' if not d else 'DIFFERENT ' + str(d[:3])}; {t[0]} cancels, {t[1]} accepted, {t[2]} with screen fields in OLD's undo list", flush=True)
print("total: cancels, accepted, with screen fields, games, decisions:", tot, "games that differ:", bad); sys.exit(1 if bad or not tot[2] else 0)
