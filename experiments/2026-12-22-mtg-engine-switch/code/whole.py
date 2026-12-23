"""Conditions 4 and 5 of the engine switch, on one fixed program: 100,000 sound games, and the same players in both
engines. usage: python3 whole.py run [WORKERS] | report
Parts are done in any order by WORKERS threads, each through mtg/tools/slots.py with one core. A part's file appears only
when it has ended, so the program can be stopped and started again at any time: finished parts are skipped."""
import json, math, os, subprocess, sys, threading
from pathlib import Path
REPO = Path(__file__).resolve().parents[3]
W = REPO / "mtg/data.nosync/engines/whole"
NET = "net:" + str(REPO / "mtg/data.nosync/runs/play-steps/nets/i00080.safetensors") + "^4@1"
PAIRS = {"floor": ("bot:floor", "bot:floor_random", 4, 1000, 5_000_000), "net": (NET, "bot:floor", 6, 500, 6_000_000), "heur": ("bot:heuristic", "random", 2, 1000, 7_000_000)}
ENV = {**os.environ, "MTG_FORMAT": "set:FDN", "MTG_HUMAN_DECKS": str(W / "decks-clean.jsonl"), "MTG_DECK_MODEL": str(REPO / "mtg/data.nosync/human/fdn-deck-model.json"),
       "MTG_FLOOR_QUICK": "0", "MTG_MAX_GAME_SECS": "1000", "MTG_MAX_THINKING_SECS": "1000"}  # phase's limits by the clock would cut games on a busy computer

def parts():
    games = [(f"{n}-{e}-{k}", ["games", "--games", g, "--seed", s + k * g, "--a", a, "--b", b, "--engine", e]) for n, (a, b, m, g, s) in PAIRS.items() for k in range(m) for e in ("aky", "phase")]
    sound = [(f"sound-{k:02}", ["sound", "--games", 5000, "--seed", 1_000_000 + 5000 * k]) for k in range(20)]
    while games or sound:
        for q in (games, sound):
            if q: yield q.pop(0)

def run(workers):
    todo, lock = iter([p for p in parts() if not (W / (p[0] + ".json")).exists()]), threading.Lock()
    def work():
        while True:
            with lock: p = next(todo, None)
            if not p: return
            name, args = p
            with open(W / (name + ".part"), "w") as o, open(W / (name + ".err"), "w") as e:
                code = subprocess.run([sys.executable, str(REPO / "mtg/tools/slots.py"), "1", str(W / "aky-play"), "check", *map(str, args), "--threads", "1"], stdout=o, stderr=e, env=ENV, cwd=REPO / "mtg").returncode
            (W / (name + ".part")).rename(W / (name + (".json" if code == 0 else ".failed")))
            print(name, "ok" if code == 0 else f"FAILED {code}", flush=True)
    ts = [threading.Thread(target=work) for _ in range(workers)]
    [t.start() for t in ts]; [t.join() for t in ts]

line = lambda f: [json.loads(l) for l in f.read_text().splitlines() if l.startswith("{")][-1]

def report():
    # A part whose check found something to report counts too, and its games are named below.
    s = [line(f) for f in sorted([*W.glob("sound-*.json"), *W.glob("sound-*.failed")])]
    print(f"sound: {len(s)} parts, " + ", ".join(f"{k} {sum(d[k] for d in s)}" for k in ("games", "decisions", "failed", "refused", "repaired", "games_unnamed")), "cut off", sum(len(d["cut_off"]) for d in s))
    for f in sorted(W.glob("*.failed")):
        print("failed part:", f.name, *sorted({l.strip()[:400] for l in f.read_text().splitlines() if l.startswith("game ")}), sep="\n  ")
    for n in PAIRS:
        side = {}
        for e in ("aky", "phase"):
            ds = [line(f) for f in sorted(W.glob(f"{n}-{e}-*.json"))]
            if not ds: break
            t = sum(d["games"] for d in ds)
            side[e] = (t, {k: (sum(d["per_game"][k][0] * d["games"] for d in ds) / t, math.sqrt(sum((d["per_game"][k][1] * d["games"]) ** 2 for d in ds)) / t) for k in ds[0]["per_game"]}, [d["ends"] for d in ds])
        if len(side) < 2: print(n, "not done"); continue
        (ta, a, ea), (tp, p, ep) = side["aky"], side["phase"]
        print(f"\n{n}: {ta} games on Antikythera, {tp} on phase; ends {ea} {ep}")
        for k in a:
            if k in p:
                se = math.hypot(a[k][1], p[k][1]); z = (a[k][0] - p[k][0]) / se if se else 0.0
                print(f"  {k:26} {a[k][0]:9.3f} {p[k][0]:9.3f}   z {z:5.1f}{'  <--' if abs(z) > 2 else ''}")

if __name__ == "__main__":
    if sys.argv[1] == "run": run(int(sys.argv[2]) if len(sys.argv) > 2 else 2)
    report()
