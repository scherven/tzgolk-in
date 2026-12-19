#!/usr/bin/env python3
"""Card value from the card's text alone (phase's parsed card data), checked
against 17Lands: the heuristic lab's main test (mtg/HEURISTIC_PLAN.md).

Nothing here is fitted to human or 17Lands data. 17Lands GIH WR
(mtg/tools/l17_gih.py) is only the yardstick.

Evaluators:
- rules2: hand-written from general Limited principles (removal, card
  advantage, evasion, the vanilla test, curve), written 2026-12-19 before
  any of its numbers were looked at, and frozen. FDN is not a clean test for
  it (FDN's earlier review named cards phase misjudged); DSK, KTK and KHM are.
- learned (with --selfplay): ridge regression from text tokens + numeric
  card facts to a self-play target (our own games' IWD or GIH WR on FDN).
  FDN: 10-fold cross-validated by card. DSK/KTK/KHM: the FDN-fitted model
  applied to cards it never saw, from their text alone.
- selfplay: the self-play statistic itself (FDN only).
- extra columns from --scores NAME=FILE.json ({card: value}).

usage: python3.12 mtg/tools/text_value.py [--selfplay NAME=FILE.json ...]
           [--scores NAME=FILE.json ...] [--out REPORT.json]
"""
import argparse, json, math, random, re
from collections import Counter, defaultdict
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[2]
D = REPO / "mtg/data.nosync"
SETS = ["FDN", "DSK", "KTK", "KHM"]
SKIP = {"description", "target_prompt", "scryfall_oracle_id", "metadata", "legalities", "printings", "oracle_text",
        "name", "flavor_name", "non_ability_text", "rarities", "color_identity", "color_override"}
BASICS = {"Plains", "Island", "Swamp", "Mountain", "Forest", "Wastes"}

_DB = None


def db():
    global _DB
    if _DB is None:
        _DB = json.loads((REPO / "mtg/phase.nosync/client/public/card-data.json").read_text())
    return _DB


def face(name):
    d = db()
    return d.get(name.lower()) or d.get(name.split(" // ")[0].lower())


def mana_value(f):
    c = f.get("mana_cost") or {}
    if c.get("type") != "Cost":
        return 0
    return int(c.get("generic") or 0) + len(c.get("shards") or [])


def pips(f):
    c = f.get("mana_cost") or {}
    return len(c.get("shards") or []) if c.get("type") == "Cost" else 0


def num(x, default=0):
    if isinstance(x, (int, float)):
        return x
    if isinstance(x, dict):
        if x.get("type") == "Fixed":
            return x.get("value", default) if isinstance(x.get("value"), (int, float)) else default
        if "value" in x and isinstance(x["value"], (int, float)):
            return x["value"]
    return default


def types(f):
    return set((f.get("card_type") or {}).get("core_types") or [])


def kw_names(f):
    out = []
    for k in f.get("keywords") or []:
        out.append(k if isinstance(k, str) else next(iter(k)) if isinstance(k, dict) and k else str(k))
    return out


# ------------------------------------------------------------ text tokens

def tokens(f):
    """Bag of structural tokens: effect/condition types with their parent key,
    enum-like string fields, small numbers, keywords, core types."""
    out = Counter()

    def walk(o, parent):
        if isinstance(o, dict):
            if isinstance(o.get("type"), str):
                out[f"{parent}:{o['type']}"] += 1
            for k, v in o.items():
                if k in SKIP or k == "type":
                    continue
                if isinstance(v, str) and len(v) < 32 and " " not in v:
                    out[f"{k}={v}"] += 1
                elif isinstance(v, bool):
                    if v:
                        out[f"{k}"] += 1
                elif isinstance(v, (int, float)):
                    out[f"{k}={max(-5, min(10, int(v)))}"] += 1
                else:
                    walk(v, k)
        elif isinstance(o, list):
            for v in o:
                if isinstance(v, str) and len(v) < 32:
                    out[f"{parent}={v}"] += 1
                else:
                    walk(v, parent)

    for key in ("abilities", "triggers", "static_abilities", "replacements"):
        walk(f.get(key) or [], key)
    for k in kw_names(f):
        out[f"kw:{k}"] += 1
    for t in types(f):
        out[f"type:{t}"] += 1
    for t in (f.get("card_type") or {}).get("subtypes") or []:
        if t in ("Aura", "Equipment", "Vehicle", "Saga", "Room"):
            out[f"sub:{t}"] += 1
    return out


def numeric(f):
    t = types(f)
    mv = mana_value(f)
    p, tt = num(f.get("power")), num(f.get("toughness"))
    cre = "Creature" in t
    return {"mv": mv, "mv2": mv * mv, "pips": pips(f), "creature": float(cre), "power": p if cre else 0,
            "toughness": tt if cre else 0, "pt_vs_mv": ((p + tt) - (2 * mv + 1)) if cre else 0,
            "colors": len(f.get("color_identity") or []), "land": float("Land" in t),
            "instant": float("Instant" in t), "sorcery": float("Sorcery" in t)}


# ------------------------------------------------------------ rules2 (frozen)

KW = {"Flying": 1.0, "Menace": 0.5, "Trample": 0.3, "Deathtouch": 0.8, "Lifelink": 0.4, "FirstStrike": 0.5,
      "DoubleStrike": 1.0, "Vigilance": 0.2, "Reach": 0.2, "Haste": 0.3, "Hexproof": 0.4, "Ward": 0.4, "Flash": 0.3,
      "Prowess": 0.3, "Defender": -1.0, "Indestructible": 1.0}


def hits_creature(t):
    """Could this target be an opponent's creature?"""
    if not isinstance(t, dict):
        return False
    ty = t.get("type")
    if ty == "Any":
        return True
    if ty == "Typed":
        if t.get("controller") == "You":
            return False
        tf = [x for x in t.get("type_filters") or [] if isinstance(x, str)]
        return "Creature" in tf or "Permanent" in tf
    if ty == "Or":
        return any(hits_creature(x) for x in t.get("filters") or [])
    return False


def own(t):
    return isinstance(t, dict) and (t.get("controller") == "You" or t.get("type") in ("SelfRef", "Controller"))


def effect_value(e):
    """Value of one effect node (no recursion into sub_ability)."""
    if not isinstance(e, dict):
        return 0.0, None
    ty, tg = e.get("type"), e.get("target")
    if ty == "Destroy" and hits_creature(tg):
        return 3.0, "removal"
    if ty == "ChangeZone" and hits_creature(tg):
        dest = e.get("destination")
        if dest == "Exile":
            return 3.0, "removal"
        if dest == "Library":
            return 2.0, "removal"
        if dest == "Hand":
            return 1.0, "tempo"
    if ty == "Bounce" and hits_creature(tg):
        return 1.0, "tempo"
    if ty == "DealDamage" and hits_creature(tg):
        return 1.0 + 0.5 * min(num(e.get("amount"), 2), 5), "removal"
    if ty == "Pump" and hits_creature(tg) and num(e.get("toughness")) < 0:
        return 1.0 + 0.6 * min(-num(e.get("toughness")), 5), "removal"
    if ty == "Pump" and not hits_creature(tg):
        return 0.6, "trick"
    if ty == "Fight":
        return 2.0, "removal"
    if ty == "GainControl" and hits_creature(tg):
        return 3.5, "removal"
    if ty in ("DestroyAll", "DamageAll"):
        return 1.5, "sweeper"
    if ty == "SetTapState" and hits_creature(tg):
        return 0.4, "tempo"
    if ty == "Draw":
        return 0.9 * min(max(num(e.get("count"), 1), 1), 3), "cards"
    if ty == "Token":
        n = max(num(e.get("count"), 1), 1)
        tys = e.get("types") or []
        if "Creature" in tys or e.get("power") is not None and num(e.get("power"), 0) > 0:
            return n * (0.6 + 0.3 * (num(e.get("power"), 1) + num(e.get("toughness"), 1))), "tokens"
        return 0.3 * n, "tokens"
    if ty == "CopyTokenOf":
        return 1.5, "tokens"
    if ty == "PutCounter" and e.get("counter_type") == "P1P1":
        return 0.3 * max(num(e.get("count"), 1), 1), "counters"
    if ty == "PumpAll":
        return 1.0, "anthem"
    if ty == "Counter":
        return 1.2, "counter"
    if ty == "Mana":
        return 0.5, "mana"
    if ty == "GainLife":
        return 0.05 * num(e.get("amount"), 2), "life"
    if ty in ("Mill", "Surveil", "Scry", "Dig"):
        return 0.2, "filter"
    if ty == "Discard" and not own(tg):
        return 0.6, "discard"
    if ty == "SearchLibrary":
        return 0.3, "fix"
    return 0.0, None


def walk_effects(node, mult, acc):
    if isinstance(node, dict):
        if "effect" in node:
            v, kind = effect_value(node["effect"])
            if kind:
                acc[kind] += v * mult
        for k, v in node.items():
            if k != "effect":
                walk_effects(v, mult, acc)
    elif isinstance(node, list):
        for v in node:
            walk_effects(v, mult, acc)


def pacifism(f):
    """An aura (or static) that neutralises an enchanted/target creature."""
    for s in f.get("static_abilities") or []:
        aff = json.dumps(s.get("affected") or {})
        if "EnchantedBy" not in aff:
            continue
        mods = json.dumps(s.get("modifications") or [])
        if any(m in mods for m in ("CantAttack", "CantBlock", "RemoveAllAbilities")) or re.search(r'"SetPower", "value": [01]\b', mods):
            return True
    return False


def rules2(f):
    t = types(f)
    mv = mana_value(f)
    parts = defaultdict(float)
    if "Land" in t and "Creature" not in t:
        prod = json.dumps(f.get("abilities") or [])
        return 0.8 if prod.count('"Mana"') and len(f.get("color_identity") or []) >= 2 else 0.0, dict(parts)
    if "Creature" in t:
        p, tt = num(f.get("power")), num(f.get("toughness"))
        parts["body"] = 1.0 + max(-1.5, min(3.0, 1.5 + 0.45 * ((p + tt) - (2 * mv + 1))))
        for k in kw_names(f):
            parts["keywords"] += KW.get(k, 0.0)
    # Spells and ETB/attack triggers at full value; activated abilities (with a cost) at 0.6.
    for a in f.get("abilities") or []:
        walk_effects(a, 0.6 if a.get("cost") and a.get("kind") != "Spell" else 1.0, parts)
    for tr in f.get("triggers") or []:
        walk_effects(tr.get("execute") or {}, 1.0, parts)
    if pacifism(f):
        parts["removal"] += 2.5
    if "Creature" not in t and "Instant" not in t and "Sorcery" not in t and not any(parts.values()):
        parts["other"] += 0.5
    if parts.get("removal", 0) > 0 and mv <= 2:
        parts["cheap"] += 0.3
    if mv > 5:
        parts["cost"] -= 0.4 * (mv - 5)
    return sum(parts.values()), dict(parts)


# ------------------------------------------------------------ stats

def ranks(v):
    v = np.asarray(v, float)
    o = np.argsort(v, kind="mergesort"); r = np.empty(len(v)); r[o] = np.arange(len(v))
    # average ties
    _, inv, cnt = np.unique(v, return_inverse=True, return_counts=True)
    sums = np.bincount(inv, weights=r)
    return (sums / cnt)[inv]


def spearman(x, y):
    if len(x) < 5:
        return None
    rx, ry = ranks(x), ranks(y)
    return float(np.corrcoef(rx, ry)[0, 1])


def boot_ci(x, y, n=1000, seed=0):
    rng = np.random.default_rng(seed); x, y = np.asarray(x), np.asarray(y); m = len(x)
    s = [spearman(x[i], y[i]) for i in (rng.integers(0, m, m) for _ in range(n))]
    return float(np.percentile(s, 2.5)), float(np.percentile(s, 97.5))


def ridge(X, y, lam):
    mu, sd = X.mean(0), X.std(0) + 1e-6
    Z = (X - mu) / sd
    w = np.linalg.solve(Z.T @ Z + lam * np.eye(Z.shape[1]), Z.T @ (y - y.mean()))
    return lambda Q: ((Q - mu) / sd) @ w + y.mean()


# ------------------------------------------------------------ main

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--selfplay", action="append", default=[], help="NAME=FILE from selfplay_gih.py (FDN)")
    ap.add_argument("--selfplay-set", action="append", default=[],
                    help="SET:NAME=FILE self-play stats on any set: per-set rows, and a leave-one-set-out text model per NAME")
    ap.add_argument("--scores", action="append", default=[], help="NAME=FILE {card: value}, FDN")
    ap.add_argument("--min-games", type=int, default=300, help="self-play GIH games for a card to be a target")
    ap.add_argument("--out")
    ap.add_argument("--export", help="DIR: write each evaluator's FDN scores as DIR/SLUG.json ({card: value})")
    a = ap.parse_args()

    ref = {s: {n: v for n, v in json.loads((D / f"human/{s}-gih.json").read_text())["cards"].items()
               if n not in BASICS and v["gih_wr"] is not None and v["gih_games"] >= 500} for s in SETS}
    faces = {s: {n: face(n) for n in ref[s]} for s in SETS}
    report = {"made": __import__("time").strftime("%F %T"), "rows": []}

    def add(name, s, scores, note=""):
        cards = [n for n in ref[s] if n in scores and scores[n] is not None]
        if len(cards) < 5:
            return
        x = [scores[n] for n in cards]; y = [ref[s][n]["gih_wr"] for n in cards]
        r = spearman(x, y)
        lo, hi = boot_ci(x, y) if r is not None else (None, None)
        ca = [n for n in cards if ref[s][n].get("ata")]
        ra = spearman([scores[n] for n in ca], [-ref[s][n]["ata"] for n in ca]) if len(ca) > 20 else None
        row = {"evaluator": name, "set": s, "cards": len(cards), "spearman_vs_17L_gih": r and round(r, 3),
               "ci95": lo is not None and [round(lo, 3), round(hi, 3)], "spearman_vs_human_pick_order": ra and round(ra, 3),
               "note": note}
        report["rows"].append(row)
        if a.export and s == "FDN":
            ex = Path(a.export); ex.mkdir(parents=True, exist_ok=True)
            slug = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")
            (ex / f"{slug}.json").write_text(json.dumps({n: float(v) for n, v in scores.items() if v is not None}))
        print(f"{name:34} {s}  n={len(cards):3}  rho={r if r is None else round(r, 3):>6}  95% [{lo and round(lo, 3)}, {hi and round(hi, 3)}]"
              f"  vs-human-picks={ra if ra is None else round(ra, 3)}  {note}")

    for s in SETS:  # reference: the humans' own pick order (17Lands ATA) vs GIH
        add("REFERENCE human pick order (ATA)", s, {n: -v["ata"] for n, v in ref[s].items() if v.get("ata")})
    # rules2 and its parts
    r2 = {s: {n: rules2(f) for n, f in faces[s].items() if f} for s in SETS}
    for s in SETS:
        add("rules2 (text, hand-written)", s, {n: v[0] for n, v in r2[s].items()})
    if a.export:  # rules2 for every FDN card, lands included (drafting needs them all)
        allf = {n: face(n) for n in json.loads((D / "human/FDN-gih.json").read_text())["cards"] if n not in BASICS}
        Path(a.export, "rules2-all.json").write_text(json.dumps({n: rules2(f)[0] for n, f in allf.items() if f}))
    # simple text-only baselines
    for s in SETS:
        add("baseline: mana value (higher=better)", s, {n: mana_value(f) for n, f in faces[s].items() if f})
    for s in SETS:
        add("baseline: is creature", s, {n: float("Creature" in types(f)) for n, f in faces[s].items() if f})

    for spec in a.scores:
        name, path = spec.split("=", 1)
        add(name, "FDN", json.loads(Path(path).read_text()))

    # self-play targets and text models fitted to them
    vocab_counts = Counter()
    toks = {s: {n: tokens(f) for n, f in faces[s].items() if f} for s in SETS}
    for s in SETS:
        for c in toks[s].values():
            vocab_counts.update(set(c))
    vocab = sorted(t for t, k in vocab_counts.items() if k >= 4)
    vi = {t: i for i, t in enumerate(vocab)}

    def featurise(s, n):
        f = faces[s][n]
        v = np.zeros(len(vocab) + 12)
        for t, k in toks[s][n].items():
            if t in vi:
                v[vi[t]] = min(k, 3)
        nm = numeric(f)
        v[len(vocab):len(vocab) + len(nm)] = list(nm.values())
        v[-1] = rules2(f)[0]
        return v

    PARTS = ["body", "keywords", "removal", "tempo", "trick", "sweeper", "cards", "tokens", "counters", "anthem",
             "counter", "mana", "life", "filter", "discard", "fix", "other", "cheap", "cost"]

    def small(s, n):
        """rules2's parts + a few numeric facts: about 25 interpretable inputs."""
        f = faces[s][n]
        tot, parts = rules2(f)
        nm = numeric(f)
        return np.array([parts.get(k, 0.0) for k in PARTS] + [nm["mv"], nm["pips"], nm["creature"], nm["colors"],
                                                                nm["instant"] + nm["sorcery"], tot])

    def tuned_rows(s_train, targets, lam=10.0):
        X = np.array([small(s_train, n) for n in targets]); y = np.array([targets[n] for n in targets])
        return ridge(X, y, lam)

    for spec in a.selfplay:
        name, path = spec.split("=", 1)
        sp0 = json.loads(Path(path).read_text())
        for key in ("iwd", "gih_wr"):
            tg = {n: sp0["cards"][n][key] for n in ref["FDN"] if n in sp0["cards"] and sp0["cards"][n]["gih_games"] >= a.min_games
                  and sp0["cards"][n][key] is not None and faces["FDN"].get(n)}
            if len(tg) < 40:
                continue
            names = list(tg); idx = list(range(len(names))); random.Random(0).shuffle(idx); pred = {}
            for k in range(10):
                test = set(idx[k::10])
                m = tuned_rows("FDN", {names[i]: tg[names[i]] for i in idx if i not in test})
                for i in test:
                    pred[names[i]] = float(m(small("FDN", names[i])[None])[0])
            add(f"rules2 tuned by selfplay {name} {key}", "FDN", pred, "10-fold CV by card")
            m = tuned_rows("FDN", tg)
            for s in SETS[1:]:
                nn = [n for n in ref[s] if faces[s].get(n)]
                add(f"rules2 tuned by selfplay {name} {key}", s, {n: float(m(small(s, n)[None])[0]) for n in nn}, "fitted on FDN self-play only")
            if a.export:  # every FDN card, for drafting
                allf = [n for n in json.loads((D / "human/FDN-gih.json").read_text())["cards"] if n not in BASICS and face(n)]
                faces["FDN"].update({n: face(n) for n in allf})
                Path(a.export, f"tuned-{name}-{key}-all.json").write_text(json.dumps({n: float(m(small("FDN", n)[None])[0]) for n in allf}))
    for spec in a.selfplay:
        name, path = spec.split("=", 1)
        sp = json.loads(Path(path).read_text())
        cards_sp = sp["cards"]
        for key in ("gih_wr", "iwd"):
            add(f"selfplay {name} {key}", "FDN",
                {n: v[key] for n, v in cards_sp.items() if v["gih_games"] >= a.min_games and v[key] is not None},
                f"{sp['games']} games")
        for key in ("iwd", "gih_wr"):
            train = [n for n in ref["FDN"] if n in cards_sp and cards_sp[n]["gih_games"] >= a.min_games
                     and cards_sp[n][key] is not None and faces["FDN"].get(n)]
            if len(train) < 40:
                continue
            X = np.array([featurise("FDN", n) for n in train]); y = np.array([cards_sp[n][key] for n in train])
            for lam in (30.0, 300.0):
                # FDN: 10-fold CV by card
                pred = {}
                idx = list(range(len(train))); random.Random(0).shuffle(idx)
                for k in range(10):
                    test = set(idx[k::10]); tr = [i for i in idx if i not in test]
                    m = ridge(X[tr], y[tr], lam)
                    for i in test:
                        pred[train[i]] = float(m(X[i:i + 1])[0])
                add(f"text->selfplay {name} {key} l{int(lam)}", "FDN", pred, "10-fold CV by card")
                m = ridge(X, y, lam)
                for s in SETS[1:]:
                    names = [n for n in ref[s] if faces[s].get(n)]
                    P = m(np.array([featurise(s, n) for n in names]))
                    add(f"text->selfplay {name} {key} l{int(lam)}", s, dict(zip(names, map(float, P))), "fitted on FDN self-play only")
    # Leave-one-set-out: per player NAME, a text model fitted on the other
    # sets' self-play (targets z-scored within each set) predicts a set it
    # never saw played.
    by_name = defaultdict(dict)
    for spec in a.selfplay_set:
        sn, path = spec.split("=", 1)
        s, name = sn.split(":", 1)
        sp = json.loads(Path(path).read_text())
        by_name[name][s] = sp
        for key in ("gih_wr", "iwd"):
            add(f"selfplay {name} {key}", s,
                {n: v[key] for n, v in sp["cards"].items() if v["gih_games"] >= a.min_games and v[key] is not None},
                f"{sp['games']} games")
    for name, per in by_name.items():
        for key in ("gih_wr", "iwd"):
            data = {}; data_small = {}
            for s, sp in per.items():
                cs = [n for n in ref[s] if n in sp["cards"] and sp["cards"][n]["gih_games"] >= a.min_games
                      and sp["cards"][n][key] is not None and faces[s].get(n)]
                if len(cs) < 40:
                    continue
                y = np.array([sp["cards"][n][key] for n in cs]); y = (y - y.mean()) / (y.std() + 1e-9)
                data[s] = (np.array([featurise(s, n) for n in cs]), y)
                data_small[s] = np.array([small(s, n) for n in cs])
            for test in SETS:
                train = [s for s in data if s != test]
                if not train:
                    continue
                X = np.vstack([data[s][0] for s in train]); y = np.concatenate([data[s][1] for s in train])
                m = ridge(X, y, 300.0)
                names = [n for n in ref[test] if faces[test].get(n)]
                P = m(np.array([featurise(test, n) for n in names]))
                add(f"text->selfplay {name} {key} LOSO", test, dict(zip(names, map(float, P))), "trained on " + "+".join(train) + " self-play")
                Xs = np.vstack([data_small[s] for s in train])
                ms = ridge(Xs, y, 10.0)
                Ps = ms(np.array([small(test, n) for n in names]))
                add(f"rules2 tuned by selfplay {name} {key} LOSO", test, dict(zip(names, map(float, Ps))), "trained on " + "+".join(train) + " self-play")
    if a.out:
        Path(a.out).write_text(json.dumps(report, indent=1))


if __name__ == "__main__":
    main()
