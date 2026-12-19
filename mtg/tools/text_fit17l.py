#!/usr/bin/env python3
"""Curiosity check, NOT for agents: how well can card text predict 17Lands
GIH win rate when the model is FITTED to 17Lands, holding each set out in turn?

This breaks the usual rule (17Lands only as a yardstick) on purpose: it asks
what a text model could reach with strong-player targets, to compare with our
self-play targets. Nothing here feeds any agent.

Features (all from phase's parsed card text):
- small: rules2's parts + numeric facts (about 30, readable weights);
- big:   small + the structural token bag.

Targets: GIH WR, z-scored within each set (sets differ in average win rate).
Ridge strength is chosen by leave-one-set-out inside the training sets only.

usage: python3.12 mtg/tools/text_fit17l.py [--out FILE]
"""
import argparse, json, sys
from collections import Counter
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
import text_value as tv  # noqa: E402

PARTS = ["body", "keywords", "removal", "tempo", "trick", "sweeper", "cards", "tokens", "counters", "anthem",
         "counter", "mana", "life", "filter", "discard", "fix", "other", "cheap", "cost"]
LAMS = [1, 3, 10, 30, 100, 300, 1000, 3000, 10000, 30000]


def card_class(f):
    t = tv.types(f)
    if "Land" in t and "Creature" not in t:
        return "land"
    if "Creature" in t:
        return "creature"
    if t & {"Instant", "Sorcery"}:
        return "instant/sorcery"
    return "other permanent"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--sets", default="FDN,DSK,KTK,KHM", help="comma list, or 'all' (every human/SET-gih.json)")
    ap.add_argument("--min-cards", type=int, default=100, help="skip sets with fewer cards that have text")
    ap.add_argument("--rarity", help="JSON {card: rarity}: add printed rarity (one-hot) to the features")
    ap.add_argument("--emb", action="append", default=[], help="NAME=FILE.npz (card2vec keys, X): adds kinds "
                    "NAME (vector alone) and small+NAME")
    ap.add_argument("--kinds", help="comma list of kinds to run (default: small, big, and both per --emb)")
    a = ap.parse_args()
    EMB = {}
    for e in a.emb:
        nm, fn = e.split("=", 1)
        z = np.load(fn)
        EMB[nm] = dict(zip([str(k) for k in z["keys"]], z["X"].astype(np.float32)))
    RAR = json.loads(Path(a.rarity).read_text()) if a.rarity else None
    SETS = (sorted(p.name[:-len("-gih.json")] for p in (tv.D / "human").glob("*-gih.json"))
            if a.sets == "all" else a.sets.split(","))

    data = {}
    for s in list(SETS):
        ref = json.loads((tv.D / f"human/{s}-gih.json").read_text())["cards"]
        rows = [(n, tv.face(n), v["gih_wr"]) for n, v in ref.items()
                if n not in tv.BASICS and v["gih_wr"] is not None and v["gih_games"] >= 500]
        miss = sum(1 for r in rows if not r[1])
        rows = [r for r in rows if r[1]]
        if len(rows) < a.min_cards:
            print(f"skip {s}: {len(rows)} cards with text ({miss} missing)", flush=True)
            SETS.remove(s)
            continue
        y = np.array([r[2] for r in rows]); y = (y - y.mean()) / y.std()
        data[s] = {"names": [r[0] for r in rows], "faces": [r[1] for r in rows], "y": y,
                   "toks": [tv.tokens(r[1]) for r in rows]}

    def small(f):
        tot, parts = tv.rules2(f)
        nm = tv.numeric(f)
        v = [parts.get(k, 0.0) for k in PARTS] + list(nm.values()) + [tot]
        if RAR is not None:
            r = RAR.get(f["name"]) or RAR.get(f["name"].split(" // ")[0])
            v += [float(r == "uncommon"), float(r == "rare"), float(r == "mythic")]
        return v
    small_names = PARTS + list(tv.numeric(data["FDN"]["faces"][0]).keys()) + ["rules2_total"] + (
        ["uncommon", "rare", "mythic"] if RAR is not None else [])

    report = {"rows": [], "weights": {}, "misses": {}}

    def evec(nm, name):
        E = EMB[nm]
        v = E.get(name.lower())
        if v is None:
            v = E.get(name.split(" // ")[0].lower())
        return v if v is not None else np.zeros(len(next(iter(E.values()))), np.float32)

    def fit_eval(test, kind):
        train = [s for s in SETS if s != test]
        en = kind.split("+", 1)[1] if kind.startswith("small+") else kind if kind in EMB else None
        vocab = Counter()
        for s in train:
            for c in data[s]["toks"]:
                vocab.update(set(c))
        V = sorted(k for k, c in vocab.items() if c >= 5) if kind == "big" else []
        vi = {k: i for i, k in enumerate(V)}

        def X(s):
            out = []
            for nm_, f, tk in zip(data[s]["names"], data[s]["faces"], data[s]["toks"]):
                if en is not None:
                    v = (small(f) if kind.startswith("small+") else []) + list(evec(en, nm_))
                    out.append(v)
                    continue
                v = small(f)
                if V:
                    b = np.zeros(len(V))
                    for k, c in tk.items():
                        if k in vi:
                            b[vi[k]] = min(c, 3)
                    v = v + list(b)
                out.append(v)
            return np.array(out, float)
        Xs = {s: X(s) for s in SETS}

        def ridge(Xt, yt, lam):  # constant-safe ridge
            mu, sd = Xt.mean(0), Xt.std(0)
            sd = np.where(sd < 1e-3, 1.0, sd)
            Z = (Xt - mu) / sd
            w = np.linalg.solve(Z.T @ Z + lam * np.eye(Z.shape[1]), Z.T @ (yt - yt.mean()))
            return (lambda Q: ((Q - mu) / sd) @ w + yt.mean()), w / sd

        # choose lambda by leave-one-set-out within the training sets
        best = None
        for lam in LAMS:
            rs = []
            folds = [train[i::5] for i in range(min(5, len(train)))]  # inner CV by groups of sets
            for fold in folds:
                tr = [s for s in train if s not in fold]
                m, _ = ridge(np.vstack([Xs[s] for s in tr]), np.concatenate([data[s]["y"] for s in tr]), lam)
                rs += [tv.spearman(m(Xs[i]), data[i]["y"]) for i in fold]
            if best is None or np.mean(rs) > best[1]:
                best = (lam, float(np.mean(rs)))
        lam = best[0]
        m, w = ridge(np.vstack([Xs[s] for s in train]), np.concatenate([data[s]["y"] for s in train]), lam)
        pred = m(Xs[test]); y = data[test]["y"]
        r = tv.spearman(pred, y); lo, hi = tv.boot_ci(pred, y)
        r2 = tv.spearman([tv.rules2(f)[0] for f in data[test]["faces"]], y)
        row = {"model": kind, "test": test, "trained_on": "+".join(train), "lambda": lam, "inner_rho": round(best[1], 3),
               "rho": round(r, 3), "ci95": [round(lo, 3), round(hi, 3)], "rules2_rho": round(r2, 3), "n": len(y), "by_class": {}}
        # cards not printed in any training set (no reprint carries its answer over)
        seen = {n for s in train for n in data[s]["names"]}
        new = [i for i, n in enumerate(data[test]["names"]) if n not in seen]
        if len(new) >= 12:
            row["new"] = {"n": len(new), "rho": round(tv.spearman(pred[new], y[new]), 3)}
        cls = [card_class(f) for f in data[test]["faces"]]
        for c in ("creature", "instant/sorcery", "other permanent", "land"):
            idx = [i for i, x in enumerate(cls) if x == c]
            if len(idx) >= 12:
                row["by_class"][c] = {"n": len(idx), "rho": round(tv.spearman(pred[idx], y[idx]), 3)}
        report["rows"].append(row)
        if kind == "small":
            report["weights"][test] = dict(sorted(zip(small_names, map(float, w)), key=lambda kv: -abs(kv[1])))
        # biggest misses: rank difference
        rp = tv.ranks(pred) / (len(y) - 1); ry = tv.ranks(y) / (len(y) - 1)
        d = rp - ry
        o = np.argsort(d)
        names = data[test]["names"]
        report["misses"][f"{kind} {test}"] = {
            "underrated (17L likes, model doesn't)": [(names[i], round(float(ry[i]), 2), round(float(rp[i]), 2)) for i in o[:12]],
            "overrated (model likes, 17L doesn't)": [(names[i], round(float(ry[i]), 2), round(float(rp[i]), 2)) for i in o[::-1][:12]]}
        bc = "  ".join(f"{k} {v['rho']} (n={v['n']})" for k, v in row["by_class"].items())
        nw = f"new {row['new']['rho']} (n={row['new']['n']})" if "new" in row else ""
        print(f"{kind:5} test {test}  rho={r:.3f} [{lo:.2f},{hi:.2f}]  rules2={r2:.3f}  lambda={lam}  {nw} | {bc}",
              flush=True)

    kinds = a.kinds.split(",") if a.kinds else ["small", "big"] + [k for n in EMB for k in (n, "small+" + n)]
    for kind in kinds:
        for test in SETS:
            fit_eval(test, kind)
    if a.out:
        Path(a.out).write_text(json.dumps(report, indent=1))


if __name__ == "__main__":
    main()
