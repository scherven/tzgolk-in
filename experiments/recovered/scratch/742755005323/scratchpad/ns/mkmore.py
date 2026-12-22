"""Batches for the value sweeps (v2), tokens (r4), extra targets (a1, a3) and distillation (d1)."""
import json
import sys
from pathlib import Path

D = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/net-study/batches")
E = dict(inputs="ents", iddrop=0.6, libdrop=0.95)
AUX = {"future": 1.0, "length": 0.2, "cards": 0.3}
DATA = (2000, 5000, 10000, 18000)


def write(name, B):
    names = [c["name"] for c in B]
    assert len(set(names)) == len(names)
    json.dump(B, open(D / (name + ".json"), "w"), indent=0)
    print(name, len(B))


def nm(tag, w, b, n, s=0):
    return "v-%s-%dx%d-%dk" % (tag, w, b, n // 1000) + ("-s%d" % s if s else "")


def v2():
    B = []
    for w, b, n in [(256, 6, n) for n in DATA] + [(128, 2, 18000), (1024, 12, 18000)]:
        B.append(dict(name=nm("F", w, b, n), width=w, blocks=b, games=n, inputs="full", save=int(n == 18000 and w == 256)))
    B.append(dict(name=nm("FR", 256, 6, 18000), width=256, blocks=6, games=18000, inputs="full", iddrop=0.6, libdrop=0.95, save=1))
    for n in DATA:
        B.append(dict(name=nm("D", 256, 2, n), width=256, blocks=2, games=n, inputs="dense", save=int(n == 18000)))
    B.append(dict(name=nm("D", 64, 1, 18000), width=64, blocks=1, games=18000, inputs="dense"))
    write("v2", B)


def r4():
    B = []

    def add(name, tok={}, **k):
        B.append({"name": name, "arch": "tokens", "games": 5000, "blocks": 2, "inputs": "ents", "iddrop": 0.6, "libdrop": 0.95, "tok": tok, **k})
    add("r4-t")
    add("r4-t-pool", {"kind": "pool"})
    add("r4-t-drop0.6", {"drop": 0.6})
    add("r4-t-d64L1", {"d": 64, "layers": 1})
    add("r4-t-nodense", {"dense": 0})
    add("r4-t-lr1e-4", lr=1e-4)
    add("r4-t-bagall", {"bags": "all"})
    write("r4", B)


def d1():
    B = []
    R = dict(task="distil", games=18000, lr=3e-3, sched="cos", epochs=8, evals=2, patience=16)
    for w, b in ((256, 6), (64, 1), (128, 2), (512, 6), (256, 2)):
        B.append(dict(name="d-F-%dx%d-18k" % (w, b), width=w, blocks=b, inputs="full", save=1, **R))
    B.append(dict(name="d-E-256x6-18k", width=256, blocks=6, inputs="ents", save=1, **R))
    for w, b in ((256, 6), (64, 1)):
        B.append(dict(name="d-F-%dx%d-18k-mix" % (w, b), width=w, blocks=b, inputs="full", save=1, aug=0.5, **R))
    write("d1", B)


def a1():
    B = [dict(name="a-E-256x6-%dk-all" % (n // 1000), width=256, blocks=6, games=n, aux=AUX, **E) for n in (5000, 18000)]
    B += [dict(name="a-E-256x6-18k-td%g" % lam, width=256, blocks=6, games=18000, lam=lam, boot=["a-half0", "a-half1"], **E) for lam in (0.95, 0.8)]
    write("a1", B)


for f in sys.argv[1:]:
    globals()[f]()
