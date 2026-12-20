#!/usr/bin/env python3
"""Fine-tune a card2vec encoder to predict card strength, against simpler arms.

Tasks:
- l17  (curiosity / leak arm, NOT for agents): 17Lands GIH win rate, z-scored
  per set; 5 folds of whole sets (fold = set index mod 5). Scores per held-out
  set: Spearman over all its cards and over cards never printed in a training
  set ("new"), plus per card class and per ability type.
- fdn  (clean): FDN self-play GIH win rate from heuristic self-play
  (heur-lab/sp/sp-heur.gih.json); 5-fold CV over cards, repeated. Scored
  against the self-play target and, as a yardstick only, 17Lands FDN.

Arms (any subset, --arms):
- small, big: ridge on rules features + colours / + tree-token bag (as text_fit17l, plus colours);
- frozen:NAME  ridge on frozen card vectors (NAME = a1 | a2, trained);
- mlp:NAME     small MLP on frozen card vectors;
- ft:NAME, ft0:NAME  fine-tune the whole encoder from its pretrained /
  untrained (seed 0) weights, with a linear head.

NAME a1 = card2vec.py (one sequence per card), a2 = card2vec2.py (per ability);
--enc NAME=MODEL_DIR gives each one's folder (vocab.json, ckpt.pt, emb-*.npz).

Results go to OUT (JSON), rewritten after every arm x fold; a rerun skips
finished arm x folds (stop with SIGTERM/SIGINT any time).

usage: python3.12 mtg/tools/c2v_finetune.py OUT --task l17|fdn --enc a1=DIR [--enc a2=DIR] --arms ...
"""
import argparse, json, os, signal, sys, time
from collections import Counter
from pathlib import Path

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

sys.path.insert(0, str(Path(__file__).parent))
import text_value as tv  # noqa: E402
import card2vec as c1  # noqa: E402
import card2vec2 as c2  # noqa: E402

PARTS = ["body", "keywords", "removal", "tempo", "trick", "sweeper", "cards", "tokens", "counters", "anthem",
         "counter", "mana", "life", "filter", "discard", "fix", "other", "cheap", "cost"]
LAMS = [1, 10, 100, 1000, 3000, 10000, 30000]
STOP = {"flag": False}


class Stopped(Exception):
    pass


def colours(f):
    """Pips per colour in the cost plus colour identity (the encoders see the cost; give the baselines it too)."""
    c = f.get("mana_cost") or {}
    sh = [str(x) for x in (c.get("shards") or [])] if c.get("type") == "Cost" else []
    ci = f.get("color_identity") or []
    return [sum(col in x for x in sh) for col in c1.COLORS] + [float(col in ci) for col in c1.COLORS]


def small(f):
    tot, parts = tv.rules2(f)
    return [parts.get(k, 0.0) for k in PARTS] + list(tv.numeric(f).values()) + [tot] + colours(f)


def key_of(db, name):
    k = name.lower()
    return k if k in db else name.split(" // ")[0].lower()


def card_class(f):
    t = tv.types(f)
    if "Land" in t and "Creature" not in t:
        return "land"
    if "Creature" in t:
        return "creature"
    if t & {"Instant", "Sorcery"}:
        return "instant/sorcery"
    return "other permanent"


# ------------------------------------------------------------ data

def load_l17(db, min_cards=100):
    rows = []  # (set, name, key, z)
    for p in sorted((tv.D / "human").glob("*-gih.json")):
        s = p.name[:-len("-gih.json")]
        ref = json.loads(p.read_text())["cards"]
        r = [(n, v["gih_wr"]) for n, v in ref.items() if n not in tv.BASICS and v["gih_wr"] is not None
             and v["gih_games"] >= 500 and tv.face(n)]
        if len(r) < min_cards:
            continue
        y = np.array([x[1] for x in r]); y = (y - y.mean()) / y.std()
        rows += [(s, n, key_of(db, n), float(z)) for (n, _), z in zip(r, y)]
    return rows


def load_fdn(db, min_games=1000):
    sp = json.loads((tv.D / "heur-lab/sp/sp-heur.gih.json").read_text())["cards"]
    hu = json.loads((tv.D / "human/FDN-gih.json").read_text())["cards"]
    r = [(n, v["gih_wr"]) for n, v in sp.items() if n not in tv.BASICS and v.get("gih_wr") is not None
         and v["gih_games"] >= min_games and tv.face(n)]
    y = np.array([x[1] for x in r]); y = (y - y.mean()) / y.std()
    h = [hu.get(n, {}).get("gih_wr") if hu.get(n, {}).get("gih_games", 0) >= 500 else None for n, _ in r]
    return [("FDN", n, key_of(db, n), float(z), hv) for (n, _), z, hv in zip(r, y, h)]


# ------------------------------------------------------------ ridge arms

def ridge_fit(X, y, lam):
    mu, sd = X.mean(0), X.std(0)
    sd = np.where(sd < 1e-3, 1.0, sd)
    Z = (X - mu) / sd
    w = np.linalg.solve(Z.T @ Z + lam * np.eye(Z.shape[1]), Z.T @ (y - y.mean()))
    return lambda Q: ((Q - mu) / sd) @ w + y.mean()


def ridge_cv(X, y, groups):
    """lambda by inner CV over the given groups, then fit on everything."""
    ug = sorted(set(groups)); folds = [ug[i::4] for i in range(min(4, len(ug)))]
    best = None
    for lam in LAMS:
        rs = []
        for fo in folds:
            te = np.isin(groups, fo); m = ridge_fit(X[~te], y[~te], lam)
            rs.append(tv.spearman(m(X[te]), y[te]))
        if best is None or np.mean(rs) > best[1]:
            best = (lam, np.mean(rs))
    return ridge_fit(X, y, best[0]), best[0]


def bag_features(train_keys, all_keys, db):
    toks = {k: tv.tokens(db[k]) for k in set(all_keys)}
    vocab = Counter()
    for k in set(train_keys):
        vocab.update(set(toks[k]))
    V = sorted(t for t, c in vocab.items() if c >= 5); vi = {t: i for i, t in enumerate(V)}

    def X(keys):
        out = np.zeros((len(keys), len(V)))
        for j, k in enumerate(keys):
            for t, c in toks[k].items():
                if t in vi:
                    out[j, vi[t]] = min(c, 3)
        return out
    return X


# ------------------------------------------------------------ encoders

class Encoder:
    """Uniform wrapper: vectors(keys, train) -> (B, 2d) tensor with grad."""

    def __init__(self, arch, folder, pretrained, db, dev):
        self.arch, self.db, self.dev = arch, db, dev
        self.vocab = json.loads((Path(folder) / "vocab.json").read_text())
        torch.manual_seed(0)
        self.m = (c1.Enc(len(self.vocab)) if arch == "a1" else c2.Enc2(len(self.vocab))).to(dev)
        if pretrained:
            ck = torch.load(Path(folder) / "ckpt.pt", map_location=dev)
            self.m.load_state_dict(ck["model"])
        self.cache = {}

    def _data(self, k):
        if k not in self.cache:
            f = self.db[k]
            if self.arch == "a1":
                self.cache[k] = c1.encode([c1.card_tokens(f)], self.vocab)[0]
            else:
                self.cache[k] = c2.encode_all([k], self.db, self.vocab)[0]
        return self.cache[k]

    def vectors(self, keys):
        items = [self._data(k) for k in keys]
        if self.arch == "a1":
            ids, val, seg = c1.batch(items, self.dev)
            h, pad = self.m(ids, val, seg)
            return self.m.vector(h, pad)
        ids, val, g, sm, hd = c2.make_batch(items, self.dev)
        return self.m.cards(self.m.tokens(ids, val), g, sm, hd)[1]


def finetune(enc, tr_keys, tr_y, te_keys, epochs, bs=64, lr=1e-4, seed=0):
    dev = enc.dev
    rng = np.random.default_rng(seed)
    head = nn.Sequential(nn.Dropout(0.1), nn.Linear(enc.m.mlm.in_features * 2, 1)).to(dev)
    opt = torch.optim.AdamW([{"params": enc.m.parameters(), "lr": lr}, {"params": head.parameters(), "lr": lr * 10}],
                            weight_decay=0.01)
    steps = epochs * -(-len(tr_keys) // bs); s = 0
    sched = torch.optim.lr_scheduler.LambdaLR(opt, lambda t: min(1, (t + 1) / 50) * max(0.0, 1 - t / steps))
    ty = torch.tensor(tr_y, dtype=torch.float32)
    for _ in range(epochs):
        enc.m.train(); head.train()
        perm = rng.permutation(len(tr_keys))
        for k in range(0, len(perm), bs):
            idx = perm[k:k + bs]
            p = head(enc.vectors([tr_keys[i] for i in idx]))[:, 0]
            loss = F.mse_loss(p, ty[idx].to(dev))
            opt.zero_grad(set_to_none=True); loss.backward()
            torch.nn.utils.clip_grad_norm_(list(enc.m.parameters()) + list(head.parameters()), 1.0)
            opt.step(); sched.step(); s += 1
            if dev.type == "mps":
                torch.mps.empty_cache()
            if STOP["flag"]:
                raise Stopped
    enc.m.eval(); head.eval()
    out = []
    with torch.no_grad():
        for k in range(0, len(te_keys), 128):
            out.append(head(enc.vectors(te_keys[k:k + 128]))[:, 0].float().cpu().numpy())
            if dev.type == "mps":
                torch.mps.empty_cache()
    return np.concatenate(out)


def mlp_fit(Xtr, ytr, Xte, seed=0, epochs=300):
    torch.manual_seed(seed)
    mu, sd = Xtr.mean(0), Xtr.std(0) + 1e-6
    A = torch.tensor((Xtr - mu) / sd, dtype=torch.float32); B = torch.tensor((Xte - mu) / sd, dtype=torch.float32)
    y = torch.tensor(ytr, dtype=torch.float32)
    net = nn.Sequential(nn.Dropout(0.2), nn.Linear(A.shape[1], 128), nn.GELU(), nn.Dropout(0.2), nn.Linear(128, 1))
    opt = torch.optim.AdamW(net.parameters(), lr=1e-3, weight_decay=0.05)
    for _ in range(epochs):
        net.train()
        for idx in torch.randperm(len(A)).split(256):
            loss = F.mse_loss(net(A[idx])[:, 0], y[idx]); opt.zero_grad(); loss.backward(); opt.step()
    net.eval()
    with torch.no_grad():
        return net(B)[:, 0].numpy()


# ------------------------------------------------------------ main

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("--task", choices=["l17", "fdn"], required=True)
    ap.add_argument("--enc", action="append", default=[], help="NAME=MODEL_DIR (a1 or a2)")
    ap.add_argument("--arms", required=True, help="comma list: small,big,frozen:a1,mlp:a1,ft:a1,ft0:a1,...")
    ap.add_argument("--epochs", type=int, help="fine-tune epochs (default l17 6, fdn 40)")
    ap.add_argument("--decolour", action="store_true",
                    help="target minus its linear fit on colour features (within each set), re-z-scored: "
                         "scores card understanding beyond which colours are strong")
    ap.add_argument("--repeats", type=int, default=3, help="fdn: CV repeats")
    ap.add_argument("--device", default="mps" if torch.backends.mps.is_available() else "cpu")
    ap.add_argument("--gpu-frac", type=float, default=0.4)
    a = ap.parse_args()
    try:
        os.nice(15)
    except OSError:
        pass
    torch.set_num_threads(2)
    np.seterr(all="ignore")
    for sg in (signal.SIGTERM, signal.SIGINT):
        signal.signal(sg, lambda *_: STOP.update(flag=True))
    dev = torch.device(a.device)
    if dev.type == "mps":
        torch.mps.set_per_process_memory_fraction(a.gpu_frac)
    ENC = dict(e.split("=", 1) for e in a.enc)
    db = tv.db()
    epochs = a.epochs or (6 if a.task == "l17" else 40)

    rows = load_l17(db) if a.task == "l17" else load_fdn(db)
    keys = [r[2] for r in rows]; y = np.array([r[3] for r in rows]); names = [r[1] for r in rows]
    sets = [r[0] for r in rows]
    if a.decolour:
        for s_ in sorted(set(sets)):
            ii = np.array([i for i, x in enumerate(sets) if x == s_])
            C = np.array([colours(db[keys[i]]) for i in ii], float)
            C = np.hstack([C, np.ones((len(ii), 1))])
            w = np.linalg.lstsq(C, y[ii], rcond=None)[0]
            r_ = y[ii] - C @ w
            y[ii] = (r_ - r_.mean()) / r_.std()
    if a.task == "l17":
        S = sorted(set(sets)); fold_of_set = {s: i % 5 for i, s in enumerate(S)}
        folds = [(f"f{i}", np.array([fold_of_set[s] == i for s in sets])) for i in range(5)]
        groups = np.array(sets)
    else:
        folds = []
        for r in range(a.repeats):
            perm = np.random.default_rng(100 + r).permutation(len(rows))
            for i in range(5):
                te = np.zeros(len(rows), bool); te[perm[i::5]] = True
                folds.append((f"r{r}f{i}", te))
        groups = np.arange(len(rows)) % 4  # inner CV groups for ridge
    print(f"task {a.task}: {len(rows)} rows, {len(set(sets))} sets, {len(folds)} folds, arms {a.arms}", flush=True)

    out = Path(a.out)
    res = json.loads(out.read_text()) if out.exists() else {"task": a.task, "preds": {}}
    SM = np.array([small(db[k]) for k in keys])
    emb = {}

    def frozen(name):
        if name not in emb:
            z = np.load(Path(ENC[name]) / "emb-trained.npz")
            m = {str(k): v for k, v in zip(z["keys"], z["X"].astype(np.float32))}
            emb[name] = np.array([m[k] for k in keys])
        return emb[name]

    try:
        for arm in a.arms.split(","):
            kind, _, nm = arm.partition(":")
            for fname, te in folds:
                tag = f"{arm}|{fname}"
                if tag in res["preds"]:
                    continue
                t0 = time.time()
                tr = ~te
                if kind in ("small", "big"):
                    X = SM
                    if kind == "big":
                        bx = bag_features([keys[i] for i in np.nonzero(tr)[0]], keys, db)
                        X = np.hstack([SM, bx(keys)])
                    m, lam = ridge_cv(X[tr], y[tr], groups[tr])
                    p = m(X[te])
                elif kind == "colours":
                    X = np.array([colours(db[k]) for k in keys]); m, lam = ridge_cv(X[tr], y[tr], groups[tr]); p = m(X[te])
                elif kind == "frozen":
                    X = frozen(nm); m, lam = ridge_cv(X[tr], y[tr], groups[tr]); p = m(X[te])
                elif kind == "mlp":
                    X = frozen(nm); p = mlp_fit(X[tr], y[tr], X[te])
                elif kind in ("ft", "ft0"):
                    enc = Encoder(nm, ENC[nm], kind == "ft", db, dev)
                    trk = [keys[i] for i in np.nonzero(tr)[0]]
                    p = finetune(enc, trk, y[tr], [keys[i] for i in np.nonzero(te)[0]], epochs)
                    del enc
                else:
                    raise SystemExit(f"unknown arm {arm}")
                res["preds"][tag] = {"idx": np.nonzero(te)[0].tolist(), "pred": [round(float(v), 4) for v in p]}
                print(f"{tag}: rho {tv.spearman(p, y[te]):.3f}  ({time.time() - t0:.0f}s)", flush=True)
                tmp = out.with_suffix(".tmp"); tmp.write_text(json.dumps(res)); os.replace(tmp, out)
    except Stopped:
        print("stopped; finished folds are saved", flush=True)
        sys.exit(130)

    # ---- summary
    cls = [card_class(db[k]) for k in keys]; kinds = [c2.ability_kinds(db[k]) for k in keys]
    summ = {}
    for arm in a.arms.split(","):
        P = {}
        for fname, te in folds:
            d = res["preds"].get(f"{arm}|{fname}")
            if d:
                for i, v in zip(d["idx"], d["pred"]):
                    P.setdefault(i, []).append(v)
        idx = np.array(sorted(P)); pr = np.array([np.mean(P[i]) for i in idx])
        row = {}
        if a.task == "l17":
            per = {}
            for s in sorted(set(sets)):
                ii = [j for j, i in enumerate(idx) if sets[i] == s]
                fo = fold_of_set[s]
                seen = {names[i] for i in range(len(rows)) if fold_of_set[sets[i]] != fo}
                new = [j for j in ii if names[idx[j]] not in seen]
                per[s] = {"rho": tv.spearman(pr[ii], y[idx[ii]]),
                          "new": tv.spearman(pr[new], y[idx[new]]) if len(new) >= 12 else None}
                for lab, sub in [("class:" + c, [j for j in ii if cls[idx[j]] == c]) for c in
                                 ("creature", "instant/sorcery", "other permanent", "land")] + \
                                [("kind:" + k, [j for j in ii if k in kinds[idx[j]]]) for k in
                                 ("spell", "activated", "triggered", "static", "replacement", "vanilla/keywords")]:
                    if len(sub) >= 12:
                        per[s][lab] = tv.spearman(pr[sub], y[idx[sub]])
            row["per_set"] = per
            row["mean_rho"] = float(np.mean([v["rho"] for v in per.values()]))
            row["mean_new"] = float(np.nanmean([v["new"] for v in per.values() if v["new"] is not None]))
            labs = sorted({k for v in per.values() for k in v if ":" in k})
            row["by"] = {lab: float(np.nanmean([v[lab] for v in per.values() if lab in v])) for lab in labs}
        else:
            row["rho_sp"] = tv.spearman(pr, y[idx])
            hv = [(p_, rows[i][4]) for p_, i in zip(pr, idx) if rows[i][4] is not None]
            row["rho_17l"] = tv.spearman([h[0] for h in hv], [h[1] for h in hv])
            row["by"] = {}
            for lab, sub in [("class:" + c, [j for j, i in enumerate(idx) if cls[i] == c]) for c in
                             ("creature", "instant/sorcery", "other permanent")] + \
                            [("kind:" + k, [j for j, i in enumerate(idx) if k in kinds[i]]) for k in
                             ("spell", "activated", "triggered", "static", "vanilla/keywords")]:
                if len(sub) >= 12:
                    row["by"][lab] = tv.spearman(pr[sub], y[idx[sub]])
        summ[arm] = row
        brief = {k: (round(v, 3) if isinstance(v, float) else v) for k, v in row.items() if k not in ("per_set", "by")}
        print(arm, brief, {k: round(v, 3) for k, v in row["by"].items()}, flush=True)
    res["summary"] = summ
    tmp = out.with_suffix(".tmp"); tmp.write_text(json.dumps(res)); os.replace(tmp, out)


if __name__ == "__main__":
    main()
