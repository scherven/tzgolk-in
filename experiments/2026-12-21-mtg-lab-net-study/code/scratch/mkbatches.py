"""Write the main sweeps' batch files (lab/net-study/batches)."""
import json
import sys
from pathlib import Path

D = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/net-study/batches")
E = dict(inputs="ents", iddrop=0.6, libdrop=0.95)
DATA = (2000, 5000, 10000, 18000)


def nm(tag, w, b, n, s=0):
    return "v-%s-%dx%d-%dk" % (tag, w, b, n // 1000) + ("-s%d" % s if s else "")


def write(name, B):
    names = [c["name"] for c in B]
    assert len(set(names)) == len(names)
    json.dump(B, open(D / (name + ".json"), "w"), indent=0)
    print(name, len(B))


def v1():
    B = []
    for w, b in ((128, 2), (256, 6), (1024, 12)):
        for n in DATA:
            B.append(dict(name=nm("E", w, b, n), width=w, blocks=b, games=n, save=int(n == 18000), **E))
    for w, b in ((256, 2), (256, 12), (512, 6), (1024, 2)):
        B.append(dict(name=nm("E", w, b, 18000), width=w, blocks=b, games=18000, save=int(w == 512), **E))
    write("v1", B)


def v2():
    B = []
    for w, b in ((128, 2), (256, 6), (1024, 12)):
        for n in DATA:
            B.append(dict(name=nm("F", w, b, n), width=w, blocks=b, games=n, inputs="full", save=int(n == 18000 and w == 256)))
    for w, b, n in ((256, 6, 5000), (256, 6, 18000), (1024, 12, 18000)):
        B.append(dict(name=nm("FR", w, b, n), width=w, blocks=b, games=n, inputs="full", iddrop=0.6, libdrop=0.95, save=int(n == 18000 and w == 256)))
    for n in DATA:
        B.append(dict(name=nm("D", 256, 2, n), width=256, blocks=2, games=n, inputs="dense", save=int(n == 18000)))
    for w, b in ((64, 1), (1024, 12)):
        B.append(dict(name=nm("D", w, b, 18000), width=w, blocks=b, games=18000, inputs="dense"))
    write("v2", B)


for f in sys.argv[1:]:
    globals()[f]()
