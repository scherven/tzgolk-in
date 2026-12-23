"""Writes the queue of the floor-parts test on Antikythera (aky-play; from 2026-12-22-mtg-floor-parts-test, where it ran on phase). usage: python make_queue.py JOB_DIR [--iters 40 --games 1000 --deals 2000 --ratio 3.8]
Recipe and step format are those of mtg/tools/model_tests.py (arm A); the arms differ in mode and in MTG_FLOOR_OFF.
A match is one process with one environment, so an arm with rules switched off can't meet arm A directly: every arm
plays arm B of its seed (mode 1, which never asks the floor) under its own MTG_FLOOR_OFF, and the heuristic bot."""
import argparse, json, sys
from pathlib import Path
REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "mtg/tools"))
import model_tests as mt

FACTS = ["does_nothing", "loses_now", "wins_now", "lethal_attack", "survive"]
OPENING = ["play_first", "mulligan", "keep"]
LANDS = ["land", "land_first", "land_colour"]
TONIGHT = ["free_block", "free_attack", "lost_attacker", "needless_chump", "small_target"]
REST = ["idle_step", "unused_mana", "harmful", "swing_back"]
ADVICE = OPENING + LANDS + TONIGHT + REST
#        arm: (mode, rules switched off, what it is)
ARMS = {"A": (4, [], "the whole floor"),
        "B": (1, [], "no floor, equal machine time"),
        "F": (4, ADVICE, "facts only: bans and forced plays, no advice"),
        "V": (4, FACTS, "advice only: nothing banned or forced"),
        "N": (4, TONIGHT, "the floor without the five pieces of advice of 2026-12-22"),
        "L": (4, LANDS, "the floor without the land advice"),
        "O": (4, OPENING, "the floor without play first, mulligan and keep"),
        "T": (4, REST, "the floor without idle step, unused mana, harmful and swing back")}

ap = argparse.ArgumentParser(); ap.add_argument("job", type=Path); ap.add_argument("--prefix", default="fp")
ap.add_argument("--iters", type=int, default=40); ap.add_argument("--games", type=int, default=1000); ap.add_argument("--deals", type=int, default=2000)
ap.add_argument("--ratio", type=float, default=3.8, help="seconds per update of a floor run over a no-floor run")
ap.add_argument("--bin", default="{run}/bin/aky-play.exe")
ap.add_argument("--seeds", type=int, default=3, help="of A, B, F and V, and of N, L, O, T after them")
a = ap.parse_args()
# Seed by seed, so that whatever is done by morning is whole seeds: A B F V of each seed first, then N L O T of each.
ORDER = [(arm, s) for s in range(1, a.seeds + 1) for arm in "ABFV"] + [(arm, s) for s in range(1, a.seeds + 1) for arm in "NLOT"]
job = a.job.resolve(); (job / "results").mkdir(parents=True, exist_ok=True)
iters = {arm: a.iters for arm in ARMS}; iters["B"] = 10 * round(a.iters * a.ratio / 10)
run = lambda arm, s: f"{a.prefix}-{arm.lower()}{s}"
net = lambda arm, s: f"net:{{repo}}/mtg/data.nosync/runs/{run(arm, s)}/nets-avg/i{iters[arm]:05d}.safetensors^{ARMS[arm][0]}"
env = lambda arm: {**({"MTG_FLOOR_OFF": ",".join(ARMS[arm][1])} if ARMS[arm][1] else {})}

def train(prio, arm, s):
    n = iters[arm]; sh = mt.share
    args = ["--players", 2, "--games", a.games, "--iters", n, "--mode", ARMS[arm][0], "--lr", 3e-4, "--lr-final", 3e-5, "--anneal-start", sh(n, 0.6),
            "--anneal-iters", sh(n, 0.4), "--epochs", 3, "--gae", 0.85, "--ent", 0.01, "--critic-dense", 64, "--value-detach", "--value-window", 20,
            "--value-holdout", 0.1, "--avg", sh(n, 0.25), "--past-prob", 0.2, "--past-every", sh(n, 1 / 6), "--eval-every", max(1, n // 2),
            "--eval-deals", 200, "--eval-vs", "bot:heuristic", "--lanes", 64, "--seed", s]
    mt.step(job, prio, run(arm, s), ["{py}", "mtg/tools/run_step.py", "{repo}/mtg/data.nosync/runs/" + run(arm, s), "--threads", "{threads}", "--bin", a.bin, *args], env(arm))

def play(prio, name, me, other, deals, seed, e):
    mt.step(job, prio, name, [a.bin, "arena", "--a", me, "--b", other, "--deals", deals, "--threads", "{threads}", "--seed", seed, "--quiet",
                              "--results", "{run}/results/" + name + ".jsonl", "--resume"], e)

for k, (arm, s) in enumerate(ORDER):
    p = 100 + 10 * k  # three digits hold 90 runs
    train(p, arm, s)
    if arm != "B":  # B of this seed is trained right after A, before any other arm
        q = p + (11 if arm == "A" else 1)
        play(q, f"{arm}-vs-B-s{s}", net(arm, s), net("B", s), a.deals, 9800 + s, env(arm))
        play(q + 1, f"{arm}-vs-heur-s{s}", net(arm, s), "bot:heuristic", a.deals // 4, 9900 + s, env(arm))
    else:
        play(p + 3, f"B-vs-heur-s{s}", net("B", s), "bot:heuristic", a.deals // 4, 9900 + s, env("B"))
        play(p + 4, f"Bfloor-vs-B-s{s}", net("B", s)[:-1] + "4", net("B", s), a.deals // 2, 9800 + s, env("A"))
mt.write(job / "arms.json", {"prefix": a.prefix, "iters": iters, "games": a.games, "deals": a.deals, "arms": {k: {"mode": v[0], "off": v[1], "what": v[2]} for k, v in ARMS.items()}, "order": ORDER})
mt.write(job / "config.json", {"kind": "job", "cmd": ["{py}", "mtg/tools/lab_queue.py", "--lane", "cpu", "--dir", "{run}/queue", "--job", "{run}", "--threads", "{threads}"]})
print(sorted(p.name for p in (job / "queue/cpu").glob("*.json")))
