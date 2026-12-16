#!/usr/bin/env python3
"""Everything else a big bird log says (ppo_collect --birds-only logs with the
extended fields: bonus cards, round goals, actions, value estimates, points).

    python3 tools/game_stats.py report --files DIR_OR_GZ ... --out NAME [--players 4] [--sets core]

Writes data/birdrank/stats/NAME.json and NAME.md. Sections:

Causal (randomly dealt, as the bird ranking):
  seats    margin by seat order (relative to the first player).
  bonus    value of being dealt each bonus card (2 dealt per seat), OLS with
           game-clustered errors; keep rate and points when kept (descriptive).
  pairs    extra value of being dealt two birds together, beyond their
           single values: mean residual of the bird model over hands holding
           the pair, shrunk toward 0 (empirical Bayes). Many pairs are tested,
           so only shrunk values well clear of noise mean anything.
  goals    which birds gain or lose value when a round goal is in the game:
           bird x goal interaction columns in the bird OLS (|z| > 4 survives
           a Bonferroni cut over all of them).
  bonusfit which birds gain value when dealt next to a bonus card that
           counts them (bird x dealt-bonus interactions, same test).
Descriptive (the net's choices; correlations, not effects):
  goalpts  round-goal points by goal and round.
  actions  action mix by round and by turn within the round, winners vs others.
  points   where points come from, winners vs others, and strategy clusters
           (k-means on each seat's point shares) with their mean margins.
  rows     birds per habitat row at the end, round of the n-th bird per row.
  setup    birds and food kept at setup, and margins by birds kept.
  decided  how settled the game is at each round start: share of games the
           seat with the best predicted margin (the net's score head) wins,
           and how well that prediction tracks the final margin.
"""

from __future__ import annotations

import argparse
import json
import math
import sys
from collections import defaultdict
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bird_value as bv  # noqa: E402

OUT = bv.ROOT / "data" / "birdrank" / "stats"
ACTS = ["play", "food", "eggs", "cards"]
CATS = ["birds", "bonus", "goals", "eggs", "cached", "tucked"]
HAB = ["forest", "grassland", "wetland"]
FOODS = ["invertebrate", "seed", "fish", "fruit", "rodent"]


def ols(rows, k, ridge_cols=None):
    """Sparse 0/1 rows (cols, y, gid) -> beta, cluster-robust cov, column counts."""
    xtx = np.zeros((k, k)); xty = np.zeros(k)
    for c, y, _ in rows:
        xtx[np.ix_(c, c)] += 1.0
        xty[c] += y
    diag = np.diag(xtx).copy()
    with np.errstate(all="ignore"):
        ainv = np.linalg.inv(xtx + np.diag(np.where(diag > 0, 1e-6, 1.0)))
        beta = ainv @ xty
        meat = bv.cluster_meat(k, ((g, c, y - beta[c].sum()) for c, y, g in rows))
        cov = ainv @ meat @ ainv
    return beta, cov, diag


def margins(g):
    sc = np.array(g["scores"], dtype=float); n = len(sc)
    return sc - (sc.sum() - sc) / (n - 1)


def report(files, a) -> dict:
    cd = bv.card_data()
    sets = a.sets.lower().split(",")
    birds = {b["id"]: b for b in cd["birds"] if b["set"].lower() in sets}
    bonus = {b["id"]: b for b in cd["bonus"] if b["set"].lower() in sets}
    goals = {g["id"]: g["name"] for g in cd["goals"]}
    nb = max(birds) + 1; nbon = max(b["id"] for b in cd["bonus"]) + 1
    npl = a.players
    acc = bv.Acc(nb, npl)

    # one pass: keep compact per-seat facts
    seat = []      # (gid, order, y, dealt tuple, bd tuple, bk, goals tuple)
    seats_y = defaultdict(list)
    bon_kept = np.zeros(nbon); bon_dealt = np.zeros(nbon); bon_pts = np.zeros(nbon)
    goal_pts = defaultdict(lambda: np.zeros((4, 2)))  # goal -> round -> (sum, n)
    act_round = np.zeros((4, 4)); act_turn = defaultdict(lambda: np.zeros(4))
    act_win = np.zeros((2, 4)); n_win = np.zeros(2)
    pts_rows = []; pts_win = np.zeros((2, 6))
    rows_end = np.zeros((2, 3)); nth_round = defaultdict(lambda: [0.0, 0])
    kept_n = defaultdict(list); food_kept = np.zeros(5)
    dec = [[] for _ in range(4)]  # per round: (gid, seat, v, y, won)
    gid = 0
    for g in bv.games(files):
        if g["n"] != npl or "goals" not in g:
            continue
        acc.add(g)
        y = margins(g); sc = g["scores"]; top = max(sc)
        winners = [p for p in range(npl) if sc[p] == top]
        gl = tuple(g["goals"])
        for r, gg in enumerate(gl):
            for p, st in enumerate(g["seats"]):
                goal_pts[gg][r] += (st["gp"][r], 1)
        for p, st in enumerate(g["seats"]):
            order = (p - g["first"]) % npl
            seats_y[order].append((gid, y[p]))
            won = 1 if p in winners else 0
            seat.append((gid, order, y[p], tuple(st["dealt"]), tuple(st["bd"]), gl))
            for b in st["bd"]:
                bon_dealt[b] += 1
            for b in st["bk"]:
                bon_kept[b] += 1; bon_pts[b] += st["pts"][1]
            rounds = st["act"].split("|")
            for r, s in enumerate(rounds):
                for t, ch in enumerate(s):
                    ai = int(ch)
                    act_round[r, ai] += 1; act_turn[(r, t)][ai] += 1
                    act_win[won, ai] += 1
            n_win[won] += 1
            pts = np.array(st["pts"], dtype=float)
            pts_rows.append((pts, y[p], won)); pts_win[won] += pts
            cnt = [0, 0, 0]
            for b, r, h in st["played"]:
                if h < 3:
                    cnt[h] += 1
                    nth_round[(h, cnt[h])][0] += r; nth_round[(h, cnt[h])][1] += 1
            rows_end[won] += cnt
            kept_n[len(st["kept"])].append(y[p])
            food_kept += st["food"][:5]
            for r in range(4):
                v = st["v"][r]
                if v is not None:
                    dec[r].append((gid, p, v, y[p], won))
        gid += 1
    if gid < 100:
        raise SystemExit(f"game_stats: only {gid} games with the extended log")
    out = {"meta": {"games": gid, "players": npl, "sets": a.sets, "files": len(files)}}
    nseat = len(seat)

    # ---- seats
    so = {}
    for o, v in sorted(seats_y.items()):
        arr = np.array([x[1] for x in v])
        so[o] = {"margin": round(float(arr.mean()), 2), "ci95": round(float(1.96 * arr.std() / math.sqrt(len(arr))), 2)}
    out["seats"] = so

    # ---- bird model (for residuals) and bonus values
    with np.errstate(all="ignore"):
        beta, cov, diag = acc.solve()
    resid = np.array([y - float(v @ beta[c]) for c, v, y, _ in acc.rows])
    ids = sorted(bonus)
    col = {b: i for i, b in enumerate(ids)}
    k = len(ids) + npl - 1
    rows = []
    for gid_, order, y, dealt, bd, _ in seat:
        c = [col[b] for b in bd if b in col]
        if order > 0:
            c.append(len(ids) + order - 1)
        rows.append((np.array(c), y, gid_))
    b_, cv, dg = ols(rows, k)
    assert np.isfinite(b_).all(), "game_stats: singular bonus fit"
    w = bon_dealt[ids] / bon_dealt[ids].sum()
    t = np.eye(len(ids)) - np.outer(np.ones(len(ids)), w)
    with np.errstate(all="ignore"):
        bc = t @ b_[:len(ids)]; bse = np.sqrt(np.maximum(np.diag(t @ cv[:len(ids), :len(ids)] @ t.T), 0))
    out["bonus"] = sorted([{
        "id": b, "name": bonus[b]["name"], "counts": bonus[b].get("counts", ""), "value": round(float(bc[i]), 2),
        "ci95": round(float(1.96 * bse[i]), 2), "n_dealt": int(bon_dealt[b]),
        "keep": round(float(bon_kept[b] / max(1, bon_dealt[b])), 3),
        "pts_when_kept": round(float(bon_pts[b] / max(1, bon_kept[b])), 2)} for i, b in enumerate(ids)],
        key=lambda r: -r["value"])

    # ---- pairs (residual method, empirical-Bayes shrinkage)
    ps = defaultdict(lambda: [0.0, 0])
    for i, (_, _, _, dealt, _, _) in enumerate(seat):
        d = sorted(dealt)
        for x in range(len(d)):
            for z in range(x + 1, len(d)):
                q = ps[(d[x], d[z])]; q[0] += resid[i]; q[1] += 1
    s2 = float(resid.var())
    est = np.array([v[0] / v[1] for v in ps.values()]); n_ = np.array([v[1] for v in ps.values()])
    se2 = s2 / n_
    tau2 = max(1e-9, float(est.var() - se2.mean()))
    shrunk = est * tau2 / (tau2 + se2)
    keys = list(ps.keys())
    order_ = np.lexsort((-est / np.sqrt(se2), -shrunk))  # by shrunk value, then z
    def pr(j):
        b1, b2 = keys[j]
        return {"birds": [birds[b1]["name"], birds[b2]["name"]], "shrunk": round(float(shrunk[j]), 2),
                "raw": round(float(est[j]), 2), "ci95": round(float(1.96 * math.sqrt(se2[j])), 2), "n": int(n_[j])}
    out["pairs"] = {"tau": round(math.sqrt(tau2), 3), "n_pairs": len(keys), "median_n": int(np.median(n_)),
                    "best": [pr(j) for j in order_[:25]], "worst": [pr(j) for j in order_[::-1][:15]]}

    # ---- interactions: bird x goal-in-game, bird x dealt bonus that counts it
    def interactions(pairs_of_seat, label):
        cols = {}
        rows = []
        for i, (gid_, order, y, dealt, bd, gl) in enumerate(seat):
            cs = []
            for key in pairs_of_seat(dealt, bd, gl):
                cs.append(cols.setdefault(key, len(cols)))
            rows.append((cs, resid[i], gid_))
        k = len(cols)
        if k == 0:
            return []
        xtx = np.zeros((k, k)); xty = np.zeros(k)
        for c, e, _ in rows:
            if c:
                xtx[np.ix_(c, c)] += 1.0; xty[c] += e
        diag = np.diag(xtx).copy()
        with np.errstate(all="ignore"):
            ainv = np.linalg.inv(xtx + np.diag(np.where(diag > 0, 1e-6, 1.0)))
            bb = ainv @ xty
            meat = bv.cluster_meat(k, ((g, c, e - bb[c].sum()) for c, e, g in rows if c))
            se = np.sqrt(np.maximum(np.diag(ainv @ meat @ ainv), 0))
        inv = {v: kk for kk, v in cols.items()}
        res = []
        for j in range(k):
            if diag[j] < 200:
                continue
            z = bb[j] / se[j] if se[j] > 0 else 0
            res.append((label(inv[j]), float(bb[j]), float(1.96 * se[j]), float(z), int(diag[j])))
        res.sort(key=lambda r: -abs(r[3]))
        return [{"what": r[0], "extra": round(r[1], 2), "ci95": round(r[2], 2), "z": round(r[3], 1), "n": r[4]}
                for r in res[:40]]

    out["goals_x_birds"] = interactions(
        lambda dealt, bd, gl: [(b, gg) for b in dealt for gg in set(gl)],
        lambda key: f"{birds[key[0]]['name']} with {goals.get(key[1], key[1])}")
    counts = {b: set(bonus[b].get("birds", [])) for b in bonus}
    out["bonus_x_birds"] = interactions(
        lambda dealt, bd, gl: [(b, bo) for bo in bd if bo in counts for b in dealt if b in counts[bo]],
        lambda key: f"{birds[key[0]]['name']} dealt with {bonus[key[1]]['name']}")

    # ---- descriptive
    out["goalpts"] = sorted([{"goal": goals.get(gg, gg), **{f"r{r + 1}": round(float(v[r, 0] / max(1, v[r, 1])), 2) for r in range(4)}}
                             for gg, v in goal_pts.items()], key=lambda r: -sum(r[f"r{i}"] for i in range(1, 5)))
    out["actions"] = {
        "by_round": {f"r{r + 1}": {ACTS[i]: round(float(act_round[r, i] / act_round[r].sum()), 3) for i in range(4)} for r in range(4)},
        "by_turn": {f"r{r + 1}t{t + 1}": {ACTS[i]: round(float(v[i] / v.sum()), 3) for i in range(4)}
                    for (r, t), v in sorted(act_turn.items()) if v.sum() > 0},
        "per_seat_winners": {ACTS[i]: round(float(act_win[1, i] / max(1, n_win[1])), 2) for i in range(4)},
        "per_seat_others": {ACTS[i]: round(float(act_win[0, i] / max(1, n_win[0])), 2) for i in range(4)},
    }
    P = np.array([p for p, _, _ in pts_rows]); Y = np.array([y for _, y, _ in pts_rows])
    out["points"] = {"mean": {CATS[i]: round(float(P[:, i].mean()), 2) for i in range(6)},
                     "winners": {CATS[i]: round(float(pts_win[1, i] / max(1, n_win[1])), 2) for i in range(6)},
                     "others": {CATS[i]: round(float(pts_win[0, i] / max(1, n_win[0])), 2) for i in range(6)},
                     "clusters": kmeans_clusters(P, Y, np.array([w for _, _, w in pts_rows]))}
    out["rows"] = {"birds_end_winners": {HAB[h]: round(float(rows_end[1, h] / max(1, n_win[1])), 2) for h in range(3)},
                   "birds_end_others": {HAB[h]: round(float(rows_end[0, h] / max(1, n_win[0])), 2) for h in range(3)},
                   "round_of_nth_bird": {f"{HAB[h]} #{i}": round(1 + v[0] / v[1], 2)
                                         for (h, i), v in sorted(nth_round.items()) if v[1] > nseat * 0.05},
                   "share_reaching_nth": {f"{HAB[h]} #{i}": round(v[1] / nseat, 3) for (h, i), v in sorted(nth_round.items())}}
    out["setup"] = {"kept_birds": {str(kk): {"share": round(len(v) / nseat, 3), "margin": round(float(np.mean(v)), 2)}
                                   for kk, v in sorted(kept_n.items())},
                    "food_kept_per_seat": {FOODS[i]: round(float(food_kept[i] / nseat), 3) for i in range(5)}}
    dd = {}
    for r in range(4):
        if not dec[r]:
            continue
        by = defaultdict(list)
        for gid_, p, v, y, won in dec[r]:
            by[gid_].append((v, y, won))
        hit = [max(x, key=lambda q: q[0])[2] for x in by.values() if len(x) == npl]
        V = np.array([q[2] for q in dec[r]]); Yv = np.array([q[3] for q in dec[r]])
        dd[f"r{r + 1}"] = {"best_predicted_wins": round(float(np.mean(hit)), 3), "chance": round(1 / npl, 3),
                           "r2_final_margin": round(float(np.corrcoef(V, Yv)[0, 1] ** 2), 3),
                           "mean_abs_error": round(float(np.abs(V - Yv).mean()), 2)}
    out["decided"] = dd
    return out


def kmeans_clusters(P, Y, W, k=5, iters=50):
    tot = P.sum(1, keepdims=True); S = P / np.maximum(tot, 1)
    rng = np.random.default_rng(0)
    C = S[rng.choice(len(S), k, replace=False)]
    for _ in range(iters):
        lab = ((S[:, None, :] - C[None]) ** 2).sum(2).argmin(1)
        C = np.array([S[lab == j].mean(0) if (lab == j).any() else C[j] for j in range(k)])
    res = []
    for j in range(k):
        m = lab == j
        res.append({"share_of_seats": round(float(m.mean()), 3), "mean_points": {CATS[i]: round(float(P[m, i].mean()), 1) for i in range(6)},
                    "margin": round(float(Y[m].mean()), 2), "win_rate": round(float(W[m].mean()), 3)})
    return sorted(res, key=lambda r: -r["margin"])


def write_md(name, d):
    L = [f"# Game statistics ({name}): {d['meta']['games']} games, {d['meta']['players']} players, {d['meta']['sets']}", ""]
    L += ["## Seat order (causal)", "", "| seat after first | margin | ± |", "|---|---|---|"]
    L += [f"| {o} | {v['margin']:+.2f} | {v['ci95']:.2f} |" for o, v in d["seats"].items()]
    L += ["", "## Bonus cards: value of being dealt (causal)", "", "| card | value | ± | keep | points when kept |", "|---|---|---|---|---|"]
    L += [f"| {r['name']} | {r['value']:+.2f} | {r['ci95']:.2f} | {r['keep']:.2f} | {r['pts_when_kept']:.1f} |" for r in d["bonus"]]
    p = d["pairs"]
    L += ["", f"## Bird pairs (causal, shrunk; spread of true pair effects ≈ {p['tau']:.2f}, median {p['median_n']} hands per pair)", "",
          "| pair | shrunk | raw | ± | hands |", "|---|---|---|---|---|"]
    L += [f"| {' + '.join(r['birds'])} | {r['shrunk']:+.2f} | {r['raw']:+.2f} | {r['ci95']:.2f} | {r['n']} |" for r in p["best"]]
    L += ["| … worst … | | | | |"]
    L += [f"| {' + '.join(r['birds'])} | {r['shrunk']:+.2f} | {r['raw']:+.2f} | {r['ci95']:.2f} | {r['n']} |" for r in p["worst"]]
    for key, title in (("goals_x_birds", "Birds that gain or lose with a round goal"), ("bonus_x_birds", "Birds that gain next to a bonus card that counts them")):
        L += ["", f"## {title} (causal; |z| > 4 is clear of noise)", "", "| | extra | ± | z | hands |", "|---|---|---|---|---|"]
        L += [f"| {r['what']} | {r['extra']:+.2f} | {r['ci95']:.2f} | {r['z']:+.1f} | {r['n']} |" for r in d[key][:25]]
    L += ["", "## Round-goal points per seat (descriptive)", "", "| goal | r1 | r2 | r3 | r4 |", "|---|---|---|---|---|"]
    L += [f"| {r['goal']} | {r['r1']} | {r['r2']} | {r['r3']} | {r['r4']} |" for r in d["goalpts"]]
    a = d["actions"]
    L += ["", "## Actions (descriptive)", "", "| | " + " | ".join(ACTS) + " |", "|---|---|---|---|---|"]
    L += [f"| {r} | " + " | ".join(f"{v[x]:.2f}" for x in ACTS) + " |" for r, v in a["by_round"].items()]
    L += [f"| per seat, winners | " + " | ".join(f"{a['per_seat_winners'][x]:.2f}" for x in ACTS) + " |",
          f"| per seat, others | " + " | ".join(f"{a['per_seat_others'][x]:.2f}" for x in ACTS) + " |"]
    L += ["", "By turn within the round:", "", "| turn | " + " | ".join(ACTS) + " |", "|---|---|---|---|---|"]
    L += [f"| {r} | " + " | ".join(f"{v[x]:.2f}" for x in ACTS) + " |" for r, v in a["by_turn"].items()]
    pt = d["points"]
    L += ["", "## Where points come from (descriptive)", "", "| | " + " | ".join(CATS) + " |", "|---|---|---|---|---|---|---|"]
    for k in ("mean", "winners", "others"):
        L += [f"| {k} | " + " | ".join(f"{pt[k][c]:.1f}" for c in CATS) + " |"]
    L += ["", "Strategy clusters (k-means on point shares):", "", "| seats | " + " | ".join(CATS) + " | margin | win rate |", "|---|---|---|---|---|---|---|---|---|"]
    L += [f"| {c['share_of_seats']:.2f} | " + " | ".join(f"{c['mean_points'][x]:.1f}" for x in CATS) + f" | {c['margin']:+.1f} | {c['win_rate']:.2f} |" for c in pt["clusters"]]
    rw = d["rows"]
    L += ["", "## Habitat rows (descriptive)", "", "| | " + " | ".join(HAB) + " |", "|---|---|---|---|",
          "| birds at end, winners | " + " | ".join(f"{rw['birds_end_winners'][h]:.2f}" for h in HAB) + " |",
          "| birds at end, others | " + " | ".join(f"{rw['birds_end_others'][h]:.2f}" for h in HAB) + " |", "",
          "| n-th bird in row | mean round played | share of seats reaching it |", "|---|---|---|"]
    L += [f"| {k} | {v:.2f} | {rw['share_reaching_nth'].get(k, 0):.2f} |" for k, v in rw["round_of_nth_bird"].items()]
    s = d["setup"]
    L += ["", "## Setup (descriptive)", "", "| birds kept | share | margin |", "|---|---|---|"]
    L += [f"| {k} | {v['share']:.3f} | {v['margin']:+.2f} |" for k, v in s["kept_birds"].items()]
    L += ["", "Food kept per seat: " + ", ".join(f"{k} {v:.2f}" for k, v in s["food_kept_per_seat"].items())]
    L += ["", "## How settled is the game (the net's predicted margin at each round start)", "",
          "| round start | best-predicted seat wins | chance | R² vs final margin | mean abs error |", "|---|---|---|---|---|"]
    L += [f"| {r} | {v['best_predicted_wins']:.2f} | {v['chance']:.2f} | {v['r2_final_margin']:.2f} | {v['mean_abs_error']:.1f} |" for r, v in d["decided"].items()]
    (OUT / f"{name}.md").write_text("\n".join(L) + "\n")


def cmd_report(a) -> int:
    files = bv.files_of(a.files)
    d = report(files, a)
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / f"{a.out}.json").write_text(json.dumps(d, indent=1))
    write_md(a.out, d)
    print(f"-> {OUT / a.out}.json, .md ({d['meta']['games']} games)")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("report")
    r.add_argument("--files", nargs="+", required=True); r.add_argument("--out", required=True)
    r.add_argument("--players", type=int, default=4); r.add_argument("--sets", default="core")
    a = ap.parse_args()
    return {"report": cmd_report}[a.cmd](a)


if __name__ == "__main__":
    sys.exit(main())
