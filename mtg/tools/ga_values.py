#!/usr/bin/env python3
"""Genetic search for drafting values, judged only by games (no human data).

Each candidate is a card-value table for one set. The heuristic drafts and
builds with it (`heuristic:values=FILE`) in pods of 4 candidate seats against
4 seats of the standard heuristic, and its fitness is the candidate seats'
game win rate. Every candidate in a generation plays the same deals (same
seed), so the comparison between them is fair; each generation gets a new
seed, so nothing over-fits one set of deals.

Genomes (--genome):
  rules  about 50 numbers: the weights of the frozen text rules (rules2, in
         text_value.py). Values come from card text, so the result applies
         to any set or cube.
  cards  one number per card of the set (the "genetic drafter"); starts from
         the heuristic's own card values.

Lands keep the heuristic's own values (the values file leaves them out).

The state (population, fitness, history) is saved after every candidate, so
a stop loses at most one evaluation. A trainctl job: RUN/STOP stops it
("now": kill the running rooms; "after": at the end of the candidate).

usage: python3.12 mtg/tools/ga_values.py OUT_DIR --genome rules|cards
         [--set FDN] [--pop 20] [--gens 15] [--rooms 200] [--threads 12]
         [--bin PATH] [--job RUN_DIR]
"""
import argparse, json, math, os, random, re, signal, subprocess, sys, time
from collections import defaultdict
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
import text_value as tv  # noqa: E402

REPO = Path(__file__).resolve().parents[2]

# ------------------------------------------------------------ rules2, parametrised
# Defaults equal the frozen rules2 (checked by --check).
DEFAULT = {
    "body_base": 1.0, "body_off": 1.5, "body_slope": 0.45, "body_lo": -1.5, "body_hi": 3.0,
    **{f"kw_{k}": v for k, v in tv.KW.items()},
    "destroy": 3.0, "exile": 3.0, "to_library": 2.0, "to_hand": 1.0, "bounce": 1.0,
    "dmg_base": 1.0, "dmg_per": 0.5, "shrink_base": 1.0, "shrink_per": 0.6, "trick": 0.6, "fight": 2.0,
    "steal": 3.5, "sweeper": 1.5, "tap": 0.4, "draw": 0.9, "tok_base": 0.6, "tok_pt": 0.3, "tok_other": 0.3,
    "copy_token": 1.5, "p1p1": 0.3, "anthem": 1.0, "counterspell": 1.2, "mana": 0.5, "life": 0.05,
    "filter": 0.2, "discard": 0.6, "search": 0.3,
    "activated_mult": 0.6, "pacifism": 2.5, "other": 0.5, "cheap": 0.3, "cost_per": 0.4,
}
NONNEG = {k for k in DEFAULT if k not in ("body_lo", "kw_Defender")}


def effect_value(e, P):
    if not isinstance(e, dict):
        return 0.0, None
    ty, tg = e.get("type"), e.get("target")
    hc = tv.hits_creature(tg)
    if ty == "Destroy" and hc:
        return P["destroy"], "removal"
    if ty == "ChangeZone" and hc:
        dest = e.get("destination")
        if dest == "Exile":
            return P["exile"], "removal"
        if dest == "Library":
            return P["to_library"], "removal"
        if dest == "Hand":
            return P["to_hand"], "tempo"
    if ty == "Bounce" and hc:
        return P["bounce"], "tempo"
    if ty == "DealDamage" and hc:
        return P["dmg_base"] + P["dmg_per"] * min(tv.num(e.get("amount"), 2), 5), "removal"
    if ty == "Pump" and hc and tv.num(e.get("toughness")) < 0:
        return P["shrink_base"] + P["shrink_per"] * min(-tv.num(e.get("toughness")), 5), "removal"
    if ty == "Pump" and not hc:
        return P["trick"], "trick"
    if ty == "Fight":
        return P["fight"], "removal"
    if ty == "GainControl" and hc:
        return P["steal"], "removal"
    if ty in ("DestroyAll", "DamageAll"):
        return P["sweeper"], "sweeper"
    if ty == "SetTapState" and hc:
        return P["tap"], "tempo"
    if ty == "Draw":
        return P["draw"] * min(max(tv.num(e.get("count"), 1), 1), 3), "cards"
    if ty == "Token":
        n = max(tv.num(e.get("count"), 1), 1)
        tys = e.get("types") or []
        if "Creature" in tys or e.get("power") is not None and tv.num(e.get("power"), 0) > 0:
            return n * (P["tok_base"] + P["tok_pt"] * (tv.num(e.get("power"), 1) + tv.num(e.get("toughness"), 1))), "tokens"
        return P["tok_other"] * n, "tokens"
    if ty == "CopyTokenOf":
        return P["copy_token"], "tokens"
    if ty == "PutCounter" and e.get("counter_type") == "P1P1":
        return P["p1p1"] * max(tv.num(e.get("count"), 1), 1), "counters"
    if ty == "PumpAll":
        return P["anthem"], "anthem"
    if ty == "Counter":
        return P["counterspell"], "counter"
    if ty == "Mana":
        return P["mana"], "mana"
    if ty == "GainLife":
        return P["life"] * tv.num(e.get("amount"), 2), "life"
    if ty in ("Mill", "Surveil", "Scry", "Dig"):
        return P["filter"], "filter"
    if ty == "Discard" and not tv.own(tg):
        return P["discard"], "discard"
    if ty == "SearchLibrary":
        return P["search"], "fix"
    return 0.0, None


def walk(node, mult, acc, P):
    if isinstance(node, dict):
        if "effect" in node:
            v, kind = effect_value(node["effect"], P)
            if kind:
                acc[kind] += v * mult
        for k, v in node.items():
            if k != "effect":
                walk(v, mult, acc, P)
    elif isinstance(node, list):
        for v in node:
            walk(v, mult, acc, P)


def rules2p(f, P):
    t = tv.types(f)
    mv = tv.mana_value(f)
    parts = defaultdict(float)
    if "Creature" in t:
        p, tt = tv.num(f.get("power")), tv.num(f.get("toughness"))
        parts["body"] = P["body_base"] + max(P["body_lo"], min(P["body_hi"], P["body_off"] + P["body_slope"] * ((p + tt) - (2 * mv + 1))))
        for k in tv.kw_names(f):
            parts["keywords"] += P.get(f"kw_{k}", 0.0)
    for a in f.get("abilities") or []:
        walk(a, P["activated_mult"] if a.get("cost") and a.get("kind") != "Spell" else 1.0, parts, P)
    for tr in f.get("triggers") or []:
        walk(tr.get("execute") or {}, 1.0, parts, P)
    if tv.pacifism(f):
        parts["removal"] += P["pacifism"]
    if "Creature" not in t and "Instant" not in t and "Sorcery" not in t and not any(parts.values()):
        parts["other"] += P["other"]
    if parts.get("removal", 0) > 0 and mv <= 2:
        parts["cheap"] += P["cheap"]
    if mv > 5:
        parts["cost"] -= P["cost_per"] * (mv - 5)
    return sum(parts.values())


# ------------------------------------------------------------ values files

def set_cards(s):
    """Non-land cards of the set, from the 17Lands card list (names only)."""
    names = json.loads((tv.D / f"human/{s}-gih.json").read_text())["cards"]
    out = {}
    for n in names:
        f = tv.face(n)
        if n in tv.BASICS or not f or ("Land" in tv.types(f) and "Creature" not in tv.types(f)):
            continue
        out[n] = f
    return out


def to_scale(scores, ref_q):
    """Rank-map scores onto the heuristic's value scale (only order matters)."""
    names = list(scores)
    order = np.argsort(np.argsort([scores[n] for n in names], kind="mergesort"), kind="mergesort")
    pos = order / max(1, len(names) - 1)
    return {n: round(float(v), 4) for n, v in zip(names, np.interp(pos, np.linspace(0, 1, len(ref_q)), ref_q))}


# ------------------------------------------------------------ games

def win_rate(path: Path):
    w = l = 0
    for line in open(path):
        d = json.loads(line)
        ag = d["agents"]
        for m in d["matches"]:
            a, b = m["seats"]
            if ag[a] == ag[b]:
                continue
            cand = a if ag[a] != "heuristic" else b
            for g in m["games"]:
                if g.get("winner") is None:
                    continue
                w += g["winner"] == cand
                l += g["winner"] != cand
    return w / max(1, w + l), w + l


class Stopped(Exception):
    pass


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("--genome", choices=["rules", "cards"], required=True)
    ap.add_argument("--set", default="FDN")
    ap.add_argument("--pop", type=int, default=20)
    ap.add_argument("--gens", type=int, default=15)
    ap.add_argument("--elite", type=int, default=5)
    ap.add_argument("--rooms", type=int, default=200)
    ap.add_argument("--threads", type=int, default=12)
    ap.add_argument("--nice", type=int, default=15, help="run at this niceness (leave the Mac usable)")
    ap.add_argument("--sigma", type=float, default=0.25, help="mutation size (fraction of a gene's scale)")
    ap.add_argument("--bin", default=str(REPO / "mtg/data.nosync/heur-lab/bin/mtg2"))
    ap.add_argument("--ref", default=str(REPO / "mtg/data.nosync/heur-lab/ref-card-value.json"))
    ap.add_argument("--job")
    ap.add_argument("--check", action="store_true", help="check rules2p(defaults) == rules2 and exit")
    a = ap.parse_args()

    os.nice(a.nice)
    cards = set_cards(a.set)
    if a.check:
        bad = [n for n, f in cards.items() if abs(rules2p(f, DEFAULT) - tv.rules2(f)[0]) > 1e-9]
        print(f"{len(cards)} cards, {len(bad)} differ: {bad[:5]}")
        return
    out = Path(a.out); out.mkdir(parents=True, exist_ok=True)
    job = Path(a.job) if a.job else None
    ref = json.loads(Path(a.ref).read_text())
    ref_q = np.sort([v for n, v in ref.items() if n in cards])
    state_f = out / "state.json"
    rng = random.Random(1234)

    if a.genome == "rules":
        keys = sorted(DEFAULT)
        scale = {k: max(abs(DEFAULT[k]), 0.2) for k in keys}
        base = dict(DEFAULT)
    else:
        keys = sorted(cards)
        base = {n: float(ref.get(n, float(np.median(ref_q)))) for n in keys}
        scale = {n: float(np.std(ref_q)) for n in keys}

    def scores_of(g):
        if a.genome == "rules":
            return {n: rules2p(f, g) for n, f in cards.items()}
        return dict(g)

    def mutate(g, sigma):
        c = dict(g)
        frac = 0.3 if a.genome == "rules" else 0.08  # genes changed per child
        for k in keys:
            if rng.random() < frac:
                c[k] = c[k] + rng.gauss(0, sigma * scale[k])
                if a.genome == "rules" and k in NONNEG:
                    c[k] = max(0.0, c[k])
        return c

    def cross(x, y):
        return {k: (x[k] if rng.random() < 0.5 else y[k]) for k in keys}

    if state_f.exists():
        S = json.loads(state_f.read_text())
    else:
        pop = [dict(base)] + [mutate(base, a.sigma * 2) for _ in range(a.pop - 1)]
        S = {"genome": a.genome, "set": a.set, "gen": 0, "pop": pop, "fit": [None] * len(pop), "games": [0] * len(pop),
             "history": [], "seed": 5000}
    if S["genome"] != a.genome:
        sys.exit("state is for another genome")

    def save():
        tmp = state_f.with_suffix(".tmp"); tmp.write_text(json.dumps(S)); os.replace(tmp, state_f)

    def status(note):
        if job:
            (job / "status.json").write_text(json.dumps({"run": job.name, "iter": S["gen"], "iters": a.gens,
                                                         "updated": time.strftime("%F %T"), "note": note}))

    def stop_mode():
        if job and (job / "STOP").exists():
            return (job / "STOP").read_text().strip() or "after"
        return None

    proc = {"p": None}

    def on_term(*_):
        if proc["p"]:
            proc["p"].terminate()
        raise Stopped()
    signal.signal(signal.SIGTERM, on_term)
    signal.signal(signal.SIGINT, on_term)
    if job:
        (job / "ppo.pid").write_text(str(os.getpid()))
        (job / "STOP").unlink(missing_ok=True)

    try:
        while S["gen"] < a.gens:
            g = S["gen"]
            seed = S["seed"] + g
            for i, cand in enumerate(S["pop"]):
                if S["fit"][i] is not None:
                    continue
                if stop_mode():
                    raise Stopped()
                vf = out / f"cand-g{g:02d}-{i:02d}.json"
                vf.write_text(json.dumps(to_scale(scores_of(cand), ref_q)))
                rf = out / f"rooms-g{g:02d}-{i:02d}.jsonl"
                rf.unlink(missing_ok=True)
                status(f"gen {g}: candidate {i + 1}/{len(S['pop'])}")
                cmd = [a.bin, "run", "--format", f"set:{a.set}", "--agents", f"heuristic:values={vf}*4,heuristic*4",
                       "--rooms", str(a.rooms), "--seed", str(seed), "--threads", str(a.threads), "--out", str(rf)]
                proc["p"] = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)  # same group: a job stop reaches it
                while proc["p"].poll() is None:
                    time.sleep(2)
                    if stop_mode() == "now":
                        proc["p"].terminate()
                        proc["p"].wait()
                        raise Stopped()
                rc = proc["p"].returncode; proc["p"] = None
                if rc != 0:
                    raise RuntimeError(f"rooms failed ({rc}): {' '.join(cmd)}")
                S["fit"][i], S["games"][i] = win_rate(rf)
                rf.unlink()  # keep the disk small: the fitness is all we need
                vf.unlink()
                save()
            # selection
            order = sorted(range(len(S["pop"])), key=lambda i: -S["fit"][i])
            best = order[0]
            se = math.sqrt(0.25 / max(1, S["games"][best]))
            S["history"].append({"gen": g, "seed": seed, "best": S["fit"][best], "mean": float(np.mean(S["fit"])),
                                 "default_or_parent": S["fit"][0], "se": round(se, 4), "time": time.strftime("%F %T")})
            (out / f"best-g{g:02d}.json").write_text(json.dumps({"fit": S["fit"][best], "genome": S["pop"][best],
                                                                  "values": to_scale(scores_of(S["pop"][best]), ref_q)}))
            print(f"gen {g}: best {S['fit'][best]:.3f}  mean {np.mean(S['fit']):.3f}  first {S['fit'][0]:.3f}  (±{1.96 * se:.3f})", flush=True)
            elite = [S["pop"][i] for i in order[:a.elite]]
            sigma = a.sigma * (0.85 ** g)
            kids = []
            while len(kids) < a.pop - a.elite:
                p1 = S["pop"][max(rng.sample(range(len(S["pop"])), 3), key=lambda i: S["fit"][i])]
                p2 = S["pop"][max(rng.sample(range(len(S["pop"])), 3), key=lambda i: S["fit"][i])]
                kids.append(mutate(cross(p1, p2), sigma))
            # elites are re-measured on the next generation's deals (no lucky survivors)
            S["pop"] = elite + kids
            S["fit"] = [None] * len(S["pop"]); S["games"] = [0] * len(S["pop"])
            S["gen"] = g + 1
            save()
        status("finished")
    except Stopped:
        save()
        status("paused")
    finally:
        if job:
            (job / "ppo.pid").unlink(missing_ok=True)


if __name__ == "__main__":
    main()
