#!/usr/bin/env python3
"""Card-swap pilot (mtg/NEXT_BRIDGE_IDEAS.md idea 3): is a card's value in a
deck measurable from paired games, and does it say something the deck scorer
doesn't?

For each sampled deck X (the final drafter's decks) and each of --cards of
its non-land cards c, X_c is X with c replaced by a basic land of the deck's
main colour. X and every X_c play the same --opps opponent decks on the same
deals (arena with a two-deck file [X, O]: deal d gives X seat d % 2, so the
same seed gives the same deals and shuffles: common random numbers), played
by the final play net on both sides. value(c in X) = win(X) - win(X_c) over
the paired games.

usage: python mtg/tools/ablate.py --out DIR [--decks 200] [--cards 5]
       [--opps 4] [--deals 10] [--workers 4] [--threads 2] [--stop FILE]
       [--set DSK --net NET --pool DECKS.jsonl --scorer SCORER.json]

The net, decks and scorer default to the FDN bridge run's; another set needs
its own.

Resumable: one line per (deck, variant, opponent) in DIR/games.jsonl; a rerun
skips what is there. Then DIR/ablate.json and ablate.md hold:
  noise        the paired standard error of one card's value, and how much
               pairing saved vs unpaired games
  signal       spread of true card values (observed variance minus noise)
  reliability  split-half correlation of each card name's mean value across
               the decks it appears in (Spearman-Brown corrected): is a card's
               value a stable thing a model could learn?
  scorer       correlation of each name's mean value with its weight in the
               deck scorer (--scorer)
"""
import argparse, collections, json, math, os, random, subprocess, sys, tempfile, threading, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "mtg/tools"))
import set_files  # noqa: E402

D = REPO / "mtg/data.nosync"
FDN = {"net": D / "runs/bridge-play/nets/i01960.safetensors", "pool": D / "runs/bridge/decks/current.jsonl",
       "scorer": D / "bridge/s-current.json"}
BASICS = {"W": "Plains", "U": "Island", "B": "Swamp", "R": "Mountain", "G": "Forest"}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--decks", type=int, default=200)
    ap.add_argument("--cards", type=int, default=5)
    ap.add_argument("--opps", type=int, default=4)
    ap.add_argument("--deals", type=int, default=10)
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--threads", type=int, default=2)
    ap.add_argument("--stop", help="stop taking new work when this file exists")
    ap.add_argument("--play-bin", default=str(D / "heur-lab/bin/mtg-play7"))
    ap.add_argument("--set", default="FDN", help="set code, or a format as MTG_FORMAT writes it")
    for k in FDN:
        ap.add_argument(f"--{k}", default=None)
    a = ap.parse_args()
    set_files.fill(ap, a, FDN)
    set_files.check_model(a.scorer, a.set)
    out = Path(a.out); out.mkdir(parents=True, exist_ok=True)
    set_files.same_set(out, a.set)
    (out / "meta.json").write_text(json.dumps({"format": set_files.fmt(a.set)}))
    pool = [json.loads(l)["deck"] for l in open(a.pool)]
    rng = random.Random(12345)
    picks = rng.sample(range(len(pool)), a.decks)
    tasks = []
    for di, i in enumerate(picks):
        X = pool[i]
        basics = collections.Counter(c for c in X if c in BASICS.values())
        land = basics.most_common(1)[0][0] if basics else "Plains"
        spells = sorted({c for c in X if c not in BASICS.values()})
        cards = rng.sample(spells, min(a.cards, len(spells)))
        opps = rng.sample([j for j in range(len(pool)) if j != i], a.opps)
        for oi, j in enumerate(opps):
            seed = 1_000_003 * (di + 1) + oi
            for card in [None] + cards:
                deck = list(X)
                if card is not None:
                    deck[deck.index(card)] = land
                tasks.append({"deck": di, "src": i, "card": card, "opp": j, "oi": oi, "seed": seed, "cards": deck})
    gf = out / "games.jsonl"
    key = lambda t: (t["deck"], t["card"] or "", t["oi"])
    done = {key(json.loads(l)) for l in open(gf)} if gf.exists() else set()
    todo = [t for t in tasks if key(t) not in done]
    print(f"{len(tasks)} tasks, {len(todo)} to do", flush=True)
    lock, n_done, t0 = threading.Lock(), [0], time.time()
    env = dict(os.environ, MTG_FORMAT=set_files.fmt(a.set))
    env.pop("MTG_DECK_MODEL", None); env.pop("MTG_HUMAN_POOLS", None)

    def work(t):
        if a.stop and Path(a.stop).exists():
            return
        with tempfile.TemporaryDirectory() as td:
            df, rf = Path(td) / "d.jsonl", Path(td) / "r.jsonl"
            df.write_text(json.dumps({"deck": t["cards"]}) + "\n" + json.dumps({"deck": pool[t["opp"]]}) + "\n")
            p = subprocess.run([a.play_bin, "arena", "--a", f"net:{a.net}", "--b", f"net:{a.net}", "--deals", str(a.deals), "--players", "2",
                                "--threads", str(a.threads), "--seed", str(t["seed"]), "--quiet", "--once", "--results", str(rf)],
                               env=dict(env, MTG_HUMAN_DECKS=str(df)), capture_output=True, text=True)
            if p.returncode != 0:
                raise RuntimeError(p.stderr[-400:])
            games = []
            for l in open(rf):
                r = json.loads(l); xs = r["deal"] % 2  # seat holding deck X
                s = r["scores"]
                games.append([str(r["deal"]), r["a_seat"], 1.0 if s[xs] > s[1 - xs] else 0.5 if s[xs] == s[1 - xs] else 0.0])
        row = {k: t[k] for k in ("deck", "src", "card", "opp", "oi", "seed")} | {"games": games}
        with lock:
            with open(gf, "a") as f:
                f.write(json.dumps(row) + "\n")
            n_done[0] += 1
            if n_done[0] % 50 == 0:
                el = time.time() - t0
                print(f"{n_done[0]}/{len(todo)}  {el / 60:.0f} min, ~{el / n_done[0] * (len(todo) - n_done[0]) / 60:.0f} min left", flush=True)

    with ThreadPoolExecutor(a.workers) as ex:
        list(ex.map(work, todo))
    if a.stop and Path(a.stop).exists():
        sys.exit(3)
    analyse(out, a.scorer)


def corr(x, y):
    n = len(x)
    if n < 3:
        return float("nan")
    mx, my = sum(x) / n, sum(y) / n
    sx = math.sqrt(sum((v - mx) ** 2 for v in x)); sy = math.sqrt(sum((v - my) ** 2 for v in y))
    return sum((u - mx) * (v - my) for u, v in zip(x, y)) / (sx * sy) if sx and sy else float("nan")


def analyse(out: Path, scorer):
    rows = [json.loads(l) for l in open(out / "games.jsonl")]
    base = {(r["deck"], r["oi"]): {(g[0], g[1]): g[2] for g in r["games"]} for r in rows if r["card"] is None}
    per = collections.defaultdict(list)  # (deck, card) -> paired diffs, one per (opp, deal): both seats averaged
    unp = collections.defaultdict(lambda: [[], []])
    for r in rows:
        if r["card"] is None or (r["deck"], r["oi"]) not in base:
            continue
        b = base[(r["deck"], r["oi"])]
        ab = {(g[0], g[1]): g[2] for g in r["games"]}
        by_deal = collections.defaultdict(list)
        for k, w in ab.items():
            if k in b:
                by_deal[k[0]].append(b[k] - w)
                unp[(r["deck"], r["card"])][0].append(b[k]); unp[(r["deck"], r["card"])][1].append(w)
        per[(r["deck"], r["card"])] += [sum(v) / len(v) for v in by_deal.values()]
    vals, ses, ses_unp = {}, [], []
    for k, d in per.items():
        n = len(d); m = sum(d) / n
        v = sum((x - m) ** 2 for x in d) / max(1, n - 1)
        vals[k] = m; ses.append(math.sqrt(v / n))
        A, B = unp[k]; va = lambda z: (sum((x - sum(z) / len(z)) ** 2 for x in z) / max(1, len(z) - 1))
        ses_unp.append(math.sqrt(va(A) / len(A) + va(B) / len(B)))
    allv = list(vals.values()); mv = sum(allv) / len(allv)
    obs_var = sum((x - mv) ** 2 for x in allv) / (len(allv) - 1)
    noise_var = sum(s * s for s in ses) / len(ses)
    by_name = collections.defaultdict(list)
    for (dk, c), v in vals.items():
        by_name[c].append(v)
    rng = random.Random(7)
    h1, h2 = [], []
    for c, v in by_name.items():
        if len(v) >= 2:
            v = v[:]; rng.shuffle(v); k = len(v) // 2
            h1.append(sum(v[:k]) / k); h2.append(sum(v[k:]) / (len(v) - k))
    r_half = corr(h1, h2); rel = 2 * r_half / (1 + r_half) if r_half == r_half and r_half > -1 else float("nan")
    W = json.load(open(scorer))["model"]["weights"]
    names = [c for c in by_name if c in W]
    r_scorer = corr([sum(by_name[c]) / len(by_name[c]) for c in names], [W[c] for c in names])
    top = sorted(((sum(v) / len(v), len(v), c) for c, v in by_name.items() if len(v) >= 3), reverse=True)
    res = {"deck_cards": len(vals), "names": len(by_name), "names_2plus": len(h1),
           "mean_value": mv, "se_paired": sum(ses) / len(ses), "se_unpaired": sum(ses_unp) / len(ses_unp),
           "observed_sd": math.sqrt(obs_var), "noise_sd": math.sqrt(noise_var), "signal_sd": math.sqrt(max(0.0, obs_var - noise_var)),
           "split_half_r": r_half, "reliability": rel, "r_with_scorer_weight": r_scorer, "scorer_names": len(names),
           "top": top[:15], "bottom": top[-15:]}
    (out / "ablate.json").write_text(json.dumps(res, indent=1))
    md = ["# Card-swap pilot", "",
          f"{res['deck_cards']} deck-card values ({res['names']} card names, {res['names_2plus']} in two or more decks).", "",
          "| | |", "|---|---|",
          f"| mean value of a card over a basic land | {mv:+.3f} |",
          f"| standard error of one value, paired | {res['se_paired']:.3f} |",
          f"| same, if the games were not paired | {res['se_unpaired']:.3f} |",
          f"| spread of observed values (sd) | {res['observed_sd']:.3f} |",
          f"| spread of true values (sd, noise removed) | {res['signal_sd']:.3f} |",
          f"| reliability of a card name's mean value across decks | {rel:.2f} (split-half r {r_half:.2f}) |",
          f"| correlation with the scorer's card weight | {r_scorer:.2f} ({len(names)} names) |", "",
          "Highest and lowest mean values (cards in 3+ decks):", "", "| card | value | decks |", "|---|---|---|"]
    md += [f"| {c} | {v:+.3f} | {n} |" for v, n, c in res["top"]] + ["| … | | |"] + [f"| {c} | {v:+.3f} | {n} |" for v, n, c in res["bottom"]]
    (out / "ablate.md").write_text("\n".join(md) + "\n")
    print("\n".join(md))


if __name__ == "__main__":
    if sys.argv[1:2] == ["--analyse"]:
        analyse(Path(sys.argv[2]))
    else:
        main()
