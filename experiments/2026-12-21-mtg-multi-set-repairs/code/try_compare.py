"""Tries check_repairs.why/compare on stored records of one old build, with one change made by hand. No games."""
import collections, sys
from pathlib import Path
import numpy as np
R = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in")
sys.path.insert(0, str(R / "experiments/2026-12-21-mtg-multi-set-repairs/code"))
import check_repairs as cr
L = R / "mtg/data.nosync/lab/perfws/ab/same"
load = lambda s, net: cr.Records(L / f"{s}-{net}-1-100-old-mtg-play11")


def patch(b, k, **new):
    for name, v in new.items():
        old = getattr(b, name)
        setattr(b, name, (lambda old, v: lambda j: v if j == k else old(j))(old, v))


def case(title, want, s, net, mode, make):
    a, b = load(s, net), load(s, net)
    k = make(a, b)
    got = cr.why(a, k, b, k, mode)
    print("ok   " if got == want else "WRONG", title, "->", got)


def surveil(a, b):
    k = next(i for i in range(len(a.act)) if any(a.obs[i][x] for x in cr.LOOKS) and len(a.options(i)) == 4)
    patch(b, k, options=np.append(a.options(k), 9).astype("<u2"), features=np.vstack([a.features(k), a.features(k)[:1]]))
    return k


def score_only(a, b):
    k = next(i for i in range(len(a.act)) if len(a.options(i)) == 4 and a.features(i)[1][cr.CARD].any())
    x = a.features(k).copy()
    x[1][66] += 3
    patch(b, k, features=x)
    return k


def action(a, b):
    for i in range(len(a.act)):
        p = a.options(i).tolist()
        if [x for x in p if 0 < x < 64] == [1, 2, 3] and not a.features(i)[p.index(1)][cr.CARD].any():
            break
    x, y = a.options(i).copy(), a.features(i).copy()
    x[p.index(1)], x[p.index(2)], x[p.index(3)] = 64 + 8 * 50 + 2, 1, 2
    y[p.index(1)][20] = 7
    patch(b, i, options=x, features=y)
    return i


def named(a, b):
    k = next(i for i in range(len(a.act)) if any(v == 0 for v in a.sparse(i)))
    x = a.sparse(k)
    x[x.index(0)] = 14 * 77
    del x[next(j for j, v in enumerate(x) if v % 14 == 11)]
    patch(b, k, sparse=x)
    return k


def token(a, b):
    k = named(a, b)
    patch(b, k, sparse=b.sparse(k) + [14 * 5 + 1, 3])
    return k


def moved(a, b):
    b.act = a.act.copy()
    b.act[7] += 1
    return 7


def position(a, b):
    b.obs = a.obs.copy()
    b.obs[9][50] += 1
    return 9


case("five answers for four at a surveil", "a surveil or scry", "FDN", "steps-start", 1, surveil)
case("the same in mode 0", "other: a surveil in mode 0", "FDN", "steps-start", 0, surveil)
case("another score for an option with a known card", "other: the options", "FDN", "steps-start", 1, score_only)
case("an action gets its card, the later ones move up", "an action has its card", "KTK", "c08-ktk-near", 0, action)
case("an unknown card in hand has a name", "a two-part card is known", "DSK", "c08-dsk-near", 0, named)
case("a new unknown card appears", "other: the cards", "DSK", "c08-dsk-near", 0, token)
case("another move from the same inputs", "other: the move", "KTK", "c08-ktk-near", 0, moved)
case("another position", "other: the position", "KTK", "c08-ktk-near", 0, position)
for s, net in (("FDN", "steps-start"), ("DSK", "c08-dsk-near"), ("KTK", "c08-ktk-near")):
    a = load(s, net)
    print(s, "games told apart by their first decision:", len(a.games), "of", sum(map(len, a.games.values())))
for s, net, mode in (("FDN", "steps-start", 1), ("KTK", "steps-ktk-near", 1)):
    o, n = (L / f"{s}-{net}-2-100-{b}-mtg-play11" for b in ("old", "new"))
    print("one build against itself:", s, mode, cr.compare(o, n, mode))
