#!/usr/bin/env python3
"""Bird values from randomised deals: what being dealt (or blind-drawing) a
bird is worth, in points, in self-play games of one agent.

    python3 tools/bird_value.py rank --run ppo4 [--from 1000] [--to 1500] [--out NAME]
    python3 tools/bird_value.py rank --files DIR_OR_GZ ... [--out NAME]
    python3 tools/bird_value.py collect --net NET.safetensors --games 100000 --dir DIR
                                        [--players 4] [--sets core] [--temp 1.0]
    python3 tools/bird_value.py stability --run ppo4 --windows 500-700,700-900
    python3 tools/bird_value.py compare NAME NAME ... [old:v2-core-c2c/gen0025]
    python3 tools/bird_value.py watch --run ppo4 [--every 100] [--refs NAME,...]

compare: rank agreement (Spearman) between saved rankings (data/birdrank/value/
NAME.json; old:RUN/NET = the earlier search-preference rating's "overall"),
the top-20 overlap, and within each ranking how well the agent's own keep
rate follows the measured value.

watch: the development of a run's ranking. Every --every iterations of the
run's bird log, ranks that window alone (NAME-iA-B) and appends a row to
data/birdrank/value/RUN-timeline.jsonl and .md: games, noise, agreement with
the previous window and with --refs, keep-vs-value agreement, the top 10.
Checks every 10 minutes; Ctrl-C stops between windows (finished windows stay).

Input: ppo_collect bird logs (birds-*.jsonl, or a run's birdlog/*.jsonl.gz),
one line per game with each seat's setup hand, kept birds, later draws and
plays, and the final scores. Games where a past net sat in one seat are left
out (one agent in every seat).

Outcome y = a seat's final score minus the mean of the other seats' scores.

Main measure, "dealt": OLS of y on 180 indicators "this bird was in the
seat's 5-card setup hand", plus seat-order dummies (relative to the first
player). Setup hands are dealt at random, so each coefficient is the causal
value of being dealt that bird under this agent's play, including the option
of discarding it. Reported as points vs the average dealt bird, with 95%
intervals from game-clustered (sandwich) standard errors: the seats of one
game share a deal and their margins sum to zero.

Secondary measure, "draw rK": in the same regression, indicators "blind-drew
this bird from the deck in round K" (src 0; which bird comes off the deck is
random). Each is centred on the draw-weighted mean of its round, so it is
the value of that bird vs an average blind draw in that round (how many
cards a seat draws is its own choice and sits in that mean). Draws from
the tray are not used: what sits in the tray is shared and the take is a choice.

Descriptive (not causal) columns: keep = share kept when dealt; played = share
played of the times the bird was held (dealt-and-kept or drawn).

Output: data/birdrank/value/NAME.json (+ .md table), NAME defaults to the run.
"""

from __future__ import annotations

import argparse
import gzip
import json
import math
import subprocess
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "data" / "birdrank" / "value"


def card_data() -> dict:
    for b in (ROOT / "target-plan" / "release" / "birdrank", ROOT / "target" / "release" / "birdrank",
              ROOT / "data.nosync" / "target-gui" / "release" / "birdrank"):
        if b.exists():
            return json.loads(subprocess.run([str(b), "--cards"], capture_output=True, text=True, check=True).stdout)
    raise SystemExit("bird_value: no birdrank binary for card names (cargo build --release --bin birdrank)")


def files_of(paths: list[str]) -> list[Path]:
    out = []
    for p in map(Path, paths):
        if p.is_dir():
            out += sorted(p.glob("birds-*.jsonl")) + sorted(p.glob("games-*.jsonl")) + sorted(p.glob("*.jsonl.gz"))
        else:
            out.append(p)
    return out


def run_files(run: str, lo: int | None, hi: int | None) -> list[Path]:
    d = ROOT / "data" / "runs" / run / "birdlog"
    fs = sorted(d.glob("i*.jsonl.gz"))
    return [f for f in fs if (lo is None or int(f.name[1:6]) >= lo) and (hi is None or int(f.name[1:6]) < hi)]


def games(files: list[Path]):
    for f in files:
        op = gzip.open if f.suffix == ".gz" else open
        with op(f, "rt") as fh:
            for line in fh:
                try:
                    g = json.loads(line)
                except json.JSONDecodeError:
                    continue  # a torn last line
                if g.get("past") is None:
                    yield g


class Acc:
    """Accumulates X'X, X'y, y'y per game, then the game-clustered sandwich
    needs X_g'e_g per game: kept as compact per-game rows and replayed in a
    second pass over the stored sparse rows."""

    def __init__(self, n_birds: int, n_players: int):
        self.nb, self.np_ = n_birds, n_players
        # columns: dealt[nb], draw r0..r3 [4*nb], seat order dummies [np-1]
        self.k = n_birds * 5 + (n_players - 1)
        self.rows: list[tuple[np.ndarray, np.ndarray, float, int]] = []  # (cols, vals, y, game)
        self.dealt = np.zeros(n_birds)
        self.kept = np.zeros(n_birds)
        self.held = np.zeros(n_birds)
        self.played = np.zeros(n_birds)
        self.n_games = 0

    def add(self, g: dict):
        n = g["n"]
        if n != self.np_:
            return
        sc = np.array(g["scores"], dtype=np.float64)
        y = sc - (sc.sum() - sc) / (n - 1)
        gid = self.n_games
        self.n_games += 1
        nb = self.nb
        for p, seat in enumerate(g["seats"]):
            cols, vals = [], []
            for b in seat["dealt"]:
                cols.append(b); vals.append(1.0)
                self.dealt[b] += 1
            for b, r, src in seat["drawn"]:
                if src == 0:
                    cols.append(nb * (1 + r) + b); vals.append(1.0)
            order = (p - g["first"]) % n
            if order > 0:
                cols.append(nb * 5 + order - 1); vals.append(1.0)
            self.rows.append((np.array(cols, dtype=np.int64), np.array(vals), float(y[p]), gid))
            kept = set(seat["kept"])
            for b in kept:
                self.kept[b] += 1
            held = kept | {b for b, _, _ in seat["drawn"]}
            playedset = {x[0] for x in seat["played"]}
            for b in held:
                self.held[b] += 1
                if b in playedset:
                    self.played[b] += 1

    def solve(self):
        k = self.k
        xtx = np.zeros((k, k))
        xty = np.zeros(k)
        for c, v, y, _ in self.rows:
            xtx[np.ix_(c, c)] += np.outer(v, v)
            xty[c] += v * y
        # Intercept-free: the 5 dealt indicators sum to 5 in every row, so they
        # carry the level. Columns never seen get a tiny ridge so the solve is defined.
        diag = np.diag(xtx).copy()
        ridge = np.where(diag > 0, 1e-6, 1.0)
        a = xtx + np.diag(ridge)
        ainv = np.linalg.inv(a)
        beta = ainv @ xty
        # Game-clustered meat.
        meat = cluster_meat(k, ((gid, c, v * (y - float(v @ beta[c]))) for c, v, y, gid in self.rows))
        cov = ainv @ meat @ ainv
        return beta, cov, diag


def cluster_meat(k: int, items) -> np.ndarray:
    """sum over games of s_g s_g', s_g = the game's summed score contributions;
    items: (game id, columns, contributions) in game order. Sparse per game."""
    meat = np.zeros((k, k))
    cur, cs, vs = None, [], []

    def flush():
        if cs:
            u, inv = np.unique(np.concatenate(cs), return_inverse=True)
            sv = np.bincount(inv, weights=np.concatenate(vs), minlength=len(u))
            meat[np.ix_(u, u)] += np.outer(sv, sv)

    for g, c, v in items:
        if g != cur:
            flush()
            cur, cs, vs = g, [], []
        if len(c):
            cs.append(np.asarray(c, dtype=np.int64)); vs.append(np.broadcast_to(np.asarray(v, dtype=float), (len(c),)))
    flush()
    return meat


def centred(beta, cov, idx, weights):
    """beta[idx] minus their weighted mean, with standard errors."""
    w = weights / weights.sum()
    m = len(idx)
    t = np.eye(m) - np.outer(np.ones(m), w)  # c = T b
    b = beta[idx]
    c = t @ b
    v = t @ cov[np.ix_(idx, idx)] @ t.T
    return c, np.sqrt(np.maximum(np.diag(v), 0))


def cmd_rank(a) -> int:
    files = files_of(a.files) if a.files else run_files(a.run, a.lo, a.hi)
    return rank_files(files, a)


def rank_files(files, a) -> int:
    if not files:
        raise SystemExit("bird_value: no bird logs found")
    cd = card_data()
    sets = a.sets.lower().split(",")
    birds = [b for b in cd["birds"] if b["set"].lower() in sets]
    nb = max(b["id"] for b in birds) + 1
    acc = Acc(nb, a.players)
    for g in games(files):
        acc.add(g)
    if acc.n_games < 100:
        raise SystemExit(f"bird_value: only {acc.n_games} games")
    with np.errstate(all="ignore"):  # macOS Accelerate raises spurious FP flags in matmul
        beta, cov, diag = acc.solve()
    ids = np.array([b["id"] for b in birds])
    assert np.isfinite(beta).all(), "bird_value: singular fit"
    with np.errstate(all="ignore"):
        dv, dse = centred(beta, cov, ids, acc.dealt[ids] + 1e-9)
    draw = []
    for r in range(4):
        cols = nb * (1 + r) + ids
        cnt = diag[cols]
        ok = cnt > 0
        with np.errstate(all="ignore"):
            v, se = centred(beta, cov, cols[ok], cnt[ok])
        full_v = np.full(len(ids), np.nan); full_se = np.full(len(ids), np.nan)
        full_v[ok], full_se[ok] = v, se
        draw.append((full_v, full_se, cnt))
    rows = []
    for j, b in enumerate(birds):
        i = b["id"]
        rows.append({
            "id": int(i), "name": b["name"], "points": b["points"], "color": b["color"], "power": b["power"],
            "dealt": round(float(dv[j]), 3), "dealt_ci95": round(float(1.96 * dse[j]), 3), "n_dealt": int(acc.dealt[i]),
            **{f"draw_r{r + 1}": (None if math.isnan(draw[r][0][j]) else round(float(draw[r][0][j]), 3)) for r in range(4)},
            **{f"draw_r{r + 1}_ci95": (None if math.isnan(draw[r][1][j]) else round(float(1.96 * draw[r][1][j]), 3)) for r in range(4)},
            "keep": round(float(acc.kept[i] / max(1, acc.dealt[i])), 3),
            "played": round(float(acc.played[i] / max(1, acc.held[i])), 3),
        })
    rows.sort(key=lambda r: -r["dealt"])
    for k, r in enumerate(rows):
        r["rank"] = k + 1
    seat = beta[nb * 5: nb * 5 + a.players - 1]
    name = a.out or (a.run or "files")
    OUT.mkdir(parents=True, exist_ok=True)
    meta = {"games": acc.n_games, "seats": len(acc.rows), "players": a.players, "sets": a.sets,
            "sources": [str(f) for f in files[:3]] + (["..."] if len(files) > 3 else []), "n_files": len(files),
            "seat_order_vs_first": [round(float(x), 3) for x in seat],
            "median_dealt_ci95": round(float(np.median([r["dealt_ci95"] for r in rows])), 3)}
    (OUT / f"{name}.json").write_text(json.dumps({"meta": meta, "birds": rows}, indent=1))
    with open(OUT / f"{name}.md", "w") as f:
        f.write(f"# Bird values ({name}): {acc.n_games} games, {a.players} players, {a.sets}\n\n")
        f.write("dealt = points vs an average dealt bird (95% CI); draw rK = vs an average blind draw in round K; "
                "keep/played descriptive\n\n")
        f.write("| rank | bird | dealt | ± | draw r1 | r2 | r3 | r4 | keep | played |\n|---|---|---|---|---|---|---|---|---|---|\n")
        fmt = lambda x: "" if x is None else f"{x:+.1f}"
        for r in rows:
            f.write(f"| {r['rank']} | {r['name']} | {r['dealt']:+.2f} | {r['dealt_ci95']:.2f} | {fmt(r['draw_r1'])} | "
                    f"{fmt(r['draw_r2'])} | {fmt(r['draw_r3'])} | {fmt(r['draw_r4'])} | {r['keep']:.2f} | {r['played']:.2f} |\n")
    print(f"bird_value: {acc.n_games} games ({len(files)} files); median 95% CI of dealt value ±{meta['median_dealt_ci95']:.2f} pt")
    print(f"seat order vs first player: {meta['seat_order_vs_first']}")
    for r in (rows[:a.show] + [None] + rows[-a.show:]) if a.show > 0 else []:
        if r is None:
            print("  ...")
            continue
        print(f"  {r['rank']:3d} {r['name'][:34]:34s} {r['dealt']:+6.2f} ±{r['dealt_ci95']:4.2f}  keep {r['keep']:.2f}  played {r['played']:.2f}")
    print(f"-> {OUT / name}.json, .md")
    return 0


def load_rank(name: str) -> dict:
    """{bird id: value} of a saved ranking; old:RUN/NET = the earlier composite."""
    if name.startswith("old:"):
        d = json.loads((ROOT / "data" / "birdrank" / name[4:] / "ranking.json").read_text())
        return {int(k): v["overall"] for k, v in d["birds"].items()}
    d = json.loads((OUT / f"{name}.json").read_text())
    return {r["id"]: r["dealt"] for r in d["birds"]}


def agreement(a: dict, b: dict) -> tuple[float, int]:
    ids = sorted(set(a) & set(b))
    top_a = set(sorted(ids, key=lambda k: -a[k])[:20]); top_b = set(sorted(ids, key=lambda k: -b[k])[:20])
    return spearman([a[k] for k in ids], [b[k] for k in ids]), len(top_a & top_b)


def keep_agreement(name: str) -> float | None:
    if name.startswith("old:"):
        return None
    d = json.loads((OUT / f"{name}.json").read_text())["birds"]
    return spearman([r["dealt"] for r in d], [r["keep"] for r in d])


def cmd_compare(a) -> int:
    rs = {n: load_rank(n) for n in a.names}
    w = max(len(n) for n in a.names)
    print("Spearman (top-20 overlap) between rankings")
    print(" " * w + "".join(f"  {n[:14]:>14s}" for n in a.names))
    for x in a.names:
        cells = []
        for y in a.names:
            if x == y:
                cells.append(f"  {'—':>14s}")
            else:
                r, o = agreement(rs[x], rs[y])
                cells.append(f"  {r:8.2f} ({o:2d})")
        print(f"{x:{w}s}" + "".join(cells))
    print("\nwithin each ranking: Spearman of the agent's keep rate vs the measured dealt value")
    for n in a.names:
        k = keep_agreement(n)
        if k is not None:
            print(f"  {n:{w}s} {k:5.2f}")
    return 0


def cmd_watch(a) -> int:
    import signal
    import time
    stop = {"n": 0}
    signal.signal(signal.SIGINT, lambda *_: stop.__setitem__("n", 1))
    refs = [r for r in (a.refs or "").split(",") if r]
    tl = OUT / f"{a.run}-timeline.jsonl"
    OUT.mkdir(parents=True, exist_ok=True)
    while not stop["n"]:
        have = {int(f.name[1:6]) for f in (ROOT / "data" / "runs" / a.run / "birdlog").glob("i*.jsonl.gz")}
        rows = [json.loads(l) for l in open(tl)] if tl.exists() else []
        done = {r["from"] for r in rows}
        k = 0
        while not stop["n"]:
            lo, hi = k * a.every, (k + 1) * a.every
            if hi - 1 not in have:
                break
            k += 1
            if lo in done:
                continue
            name = f"{a.run}-i{lo:05d}-{hi:05d}"
            ns = argparse.Namespace(files=None, run=a.run, lo=lo, hi=hi, sets=a.sets, players=a.players, out=name, show=0)
            rank_files(run_files(a.run, lo, hi), ns)
            cur = load_rank(name)
            meta = json.loads((OUT / f"{name}.json").read_text())
            row = {"from": lo, "to": hi, "name": name, "made": time.strftime("%F %T"), "games": meta["meta"]["games"],
                   "median_ci95": meta["meta"]["median_dealt_ci95"], "keep_vs_value": round(keep_agreement(name), 3),
                   "top10": [r["name"] for r in meta["birds"][:10]]}
            if rows:
                r, o = agreement(load_rank(rows[-1]["name"]), cur)
                row["vs_previous"] = {"spearman": round(r, 3), "top20_overlap": o}
            for ref in refs:
                try:
                    r, o = agreement(load_rank(ref), cur)
                    row.setdefault("vs_refs", {})[ref] = {"spearman": round(r, 3), "top20_overlap": o}
                except FileNotFoundError:
                    pass
            # Agent strength at the end of the window, when the run evaluated there.
            ev = ROOT / "data" / "runs" / a.run / "eval" / f"i{hi:05d}.summary.json"
            if ev.exists():
                e = json.loads(ev.read_text())
                row["eval_points"] = round(e.get("points_vs_baseline", float("nan")), 2)
            with open(tl, "a") as f:
                f.write(json.dumps(row) + "\n")
            rows.append(row)
            write_timeline_md(a.run, rows, refs)
            print(f"{time.strftime('%T')} {name}: {row['games']} games, ±{row['median_ci95']}, "
                  f"vs previous {row.get('vs_previous', {}).get('spearman')}", flush=True)
        for _ in range(60):
            if stop["n"]:
                break
            time.sleep(10)
    print("bird_value watch: stopped")
    return 0


def write_timeline_md(run: str, rows: list, refs: list):
    with open(OUT / f"{run}-timeline.md", "w") as f:
        f.write(f"# {run}: bird ranking as training goes\n\nEach row ranks one window of training games alone. "
                "Spearman = rank agreement (1 = same order); (n) = top-20 overlap.\n\n")
        f.write("| iterations | games | ± (median 95%) | eval pts | vs previous | " + " | ".join(f"vs {r}" for r in refs)
                + " | keep vs value | top 5 |\n|" + "---|" * (7 + len(refs)) + "\n")
        for r in rows:
            vp = r.get("vs_previous"); vr = r.get("vs_refs", {})
            cells = [f"{vr[x]['spearman']:.2f} ({vr[x]['top20_overlap']})" if x in vr else "" for x in refs]
            f.write(f"| {r['from']}–{r['to']} | {r['games']} | {r['median_ci95']:.2f} | {r.get('eval_points', '')} | "
                    + (f"{vp['spearman']:.2f} ({vp['top20_overlap']})" if vp else "") + " | " + " | ".join(cells)
                    + f" | {r['keep_vs_value']:.2f} | {', '.join(r['top10'][:5])} |\n")


def spearman(x, y) -> float:
    rx = np.argsort(np.argsort(x)); ry = np.argsort(np.argsort(y))
    return float(np.corrcoef(rx, ry)[0, 1])


def cmd_stability(a) -> int:
    """Rank agreement between bird values from separate windows of a run
    (independent games). Low agreement = noise or the agent still changing."""
    res = []
    for w in a.windows.split(","):
        lo, hi = map(int, w.split("-"))
        ns = argparse.Namespace(files=None, run=a.run, lo=lo, hi=hi, sets=a.sets, players=a.players,
                                out=f"{a.run}-w{lo}-{hi}", show=0)
        cmd_rank(ns)
        res.append(json.loads((OUT / f"{ns.out}.json").read_text()))
    by = [{r["id"]: r["dealt"] for r in x["birds"]} for x in res]
    ids = sorted(set(by[0]))
    for i in range(len(by)):
        for j in range(i + 1, len(by)):
            print(f"windows {a.windows.split(',')[i]} vs {a.windows.split(',')[j]}: "
                  f"spearman {spearman([by[i][k] for k in ids], [by[j][k] for k in ids]):.3f}")
    return 0


def cmd_collect(a) -> int:
    """A dedicated ranking run: games of one net in every seat, bird log only.
    Played in chunks of --chunk games (seed --seed + k each) into DIR/cNNN/;
    a finished chunk is gzipped to DIR/cNNN.jsonl.gz and its folder removed,
    so a rerun resumes at the first missing chunk (Ctrl-C loses only the
    chunk in flight) and the logs stay small."""
    import gzip
    import shutil
    binp = ROOT / "target-plan" / "release" / "ppo_collect"
    d = Path(a.dir); d.mkdir(parents=True, exist_ok=True)
    n_chunks = (a.games + a.chunk - 1) // a.chunk
    try:
        for k in range(n_chunks):
            gz = d / f"c{k:03d}.jsonl.gz"
            if gz.exists():
                continue
            cdir = d / f"c{k:03d}"
            shutil.rmtree(cdir, ignore_errors=True)
            g = min(a.chunk, a.games - k * a.chunk)
            cmd = [str(binp), "--net", a.net, "--out", str(cdir), "--games", str(g), "--threads", str(a.threads),
                   "--seed", str(a.seed + k), "--players", str(a.players), "--sets", a.sets, "--temp", str(a.temp), "--birds-only"]
            rc = subprocess.run(cmd).returncode
            if rc != 0 or not (cdir / "done").exists():
                print(f"bird_value collect: chunk {k} incomplete (rc {rc}); rerun to resume")
                return rc or 1
            tmp = gz.with_suffix(".tmp")
            with gzip.open(tmp, "wt", compresslevel=6) as out:
                for f in sorted(cdir.glob("birds-*.jsonl")):
                    with open(f) as fh:
                        shutil.copyfileobj(fh, out)
            tmp.replace(gz)
            shutil.rmtree(cdir)
            print(f"bird_value collect: chunk {k + 1}/{n_chunks} done", flush=True)
    except KeyboardInterrupt:
        print("bird_value collect: interrupted; finished chunks are kept, rerun to resume")
        return 130
    (d / "done").write_text(json.dumps({"games": a.games, "net": a.net, "seed": a.seed}))
    return 0


def main() -> int:
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("rank")
    r.add_argument("--run"); r.add_argument("--files", nargs="*")
    r.add_argument("--from", dest="lo", type=int); r.add_argument("--to", dest="hi", type=int)
    r.add_argument("--players", type=int, default=4); r.add_argument("--sets", default="core")
    r.add_argument("--out"); r.add_argument("--show", type=int, default=15)
    s = sub.add_parser("stability")
    s.add_argument("--run", required=True); s.add_argument("--windows", required=True)
    s.add_argument("--players", type=int, default=4); s.add_argument("--sets", default="core")
    c = sub.add_parser("collect")
    c.add_argument("--net", required=True); c.add_argument("--dir", required=True)
    c.add_argument("--games", type=int, default=100000); c.add_argument("--threads", type=int, default=12)
    c.add_argument("--seed", type=int, default=7); c.add_argument("--players", type=int, default=4)
    c.add_argument("--sets", default="core"); c.add_argument("--temp", type=float, default=1.0)
    c.add_argument("--chunk", type=int, default=20000)
    m = sub.add_parser("compare")
    m.add_argument("names", nargs="+")
    w = sub.add_parser("watch")
    w.add_argument("--run", required=True); w.add_argument("--every", type=int, default=100)
    w.add_argument("--refs", default=""); w.add_argument("--players", type=int, default=4)
    w.add_argument("--sets", default="core")
    a = ap.parse_args()
    return {"rank": cmd_rank, "stability": cmd_stability, "collect": cmd_collect,
            "compare": cmd_compare, "watch": cmd_watch}[a.cmd](a)


if __name__ == "__main__":
    sys.exit(main())
