from pathlib import Path
p = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/scorer_free.py"); t = p.read_text()
def sub(old, new):
    global t
    assert t.count(old) == 1, (t.count(old), old[:60]); t = t.replace(old, new)
sub("""       [--iters LO HI] [--prior SCORER.json --prior-games N] [--table GAMES.npz] [--bins]
""", """       [--iters LO HI] [--prior SCORER.json --prior-games N|auto] [--table GAMES.npz] [--bins]
""")
sub("""--prior pulls the weights towards another scorer, as if it came with N games
of evidence (use the last cycle's scorer to accumulate evidence over cycles).
""", """--prior pulls the weights towards another scorer, as if it came with N games
of evidence (use the last cycle's scorer to accumulate evidence over cycles).
"auto" tries several N and keeps the one that predicts games of decks outside
the fit best. Use it: labels by an older player can hurt. The bridge run's 818k
pre-run games made the scorer worse at full weight (-0.0031 +-0.0011 nats), and
any change of what the players may do (full combat) makes all old labels old.
""")
sub("""    ap.add_argument("--prior-games", type=float, default=0)
""", """    ap.add_argument("--prior-games", default="auto", help="a number, or auto")
""")
sub("""    prior = None
    if a.prior:
        w0 = weights_of(json.loads(Path(a.prior).read_text()), names)
        rows = np.random.default_rng(0).choice(len(tr), min(100000, len(tr)), replace=False)
        x = X[tr[rows, 0]] - X[tr[rows, 1]]
        with np.errstate(all="ignore"):
            H0 = (x.T @ x).astype(float) * 0.25 * a.prior_games / len(rows)  # what N such games would tell
        prior = (w0, H0)
""", """    prior, tried = None, None
    if a.prior:
        w0 = weights_of(json.loads(Path(a.prior).read_text()), names)
        rows = np.random.default_rng(0).choice(len(tr), min(100000, len(tr)), replace=False)
        x = X[tr[rows, 0]] - X[tr[rows, 1]]
        with np.errstate(all="ignore"):
            H1 = (x.T @ x).astype(float) * 0.25 / len(rows)  # what one such game would tell
        if a.prior_games == "auto":
            va = np.arange(len(M)) % 5 == 3
            v0, v1 = va[tr[:, 0]], va[tr[:, 1]]
            fitg, vg = tr[~v0 & ~v1], tr[v0 | v1]
            tried, best = [], None
            for n in (0, 3e3, 1e4, 3e4, 1e5, 3e5, 1e6):
                w, c, _ = fit_bt(X, fitg, a.C, 6, prior_w=w0 if n else None, prior_H=H1 * n if n else None)
                s = X @ w.astype(np.float32)
                q = gain(s[vg[:, 0]] - s[vg[:, 1]] + c, vg[:, 2] / 2.0)
                base = q if n == 0 else base
                tried.append({"prior_games": n, "gain": float(q.mean()), "vs_none": float((q - base).mean()), "ci95": float(1.96 * (q - base).std() / len(q) ** 0.5)})
                print(f"  prior worth {n:9.0f} games: gain {q.mean():.5f}  vs no prior {(q-base).mean():+.5f} +-{tried[-1]['ci95']:.5f}  ({len(vg)} games with a deck outside the fit)", flush=True)
                if best is None or q.mean() > best[0]:
                    best = (q.mean(), n)
            a.prior_games = best[1]
        a.prior_games = float(a.prior_games)
        print(f"prior {a.prior} counts as {a.prior_games:.0f} games")
        prior = (w0, H1 * a.prior_games) if a.prior_games > 0 else None
""")
sub("""        rep["prior"] = report("the prior scorer", X @ prior[0].astype(np.float32), 0.0, G, test, len(M))
""", """        rep["prior"] = report("the prior scorer", X @ w0.astype(np.float32), 0.0, G, test, len(M))
        rep["prior_games_tried"] = tried
""")
p.write_text(t)
