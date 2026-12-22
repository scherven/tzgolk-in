"""Diff the game logs (selfplay GameLogWriter, zstd) of arena runs game by game.
usage: difflogs.py A.log.zst B.log.zst [...]  -> per (deal, a_seat): actions, first divergence, scores."""
import struct, sys, zstandard

def read(path, aux=0):
    b = zstandard.ZstdDecompressor().stream_reader(open(path, "rb")).read()
    i, out = 0, {}
    while i < len(b):
        deal, n = struct.unpack_from("<QB", b, i); i += 9
        pol = list(b[i:i + n]); i += n
        tag, = struct.unpack_from("<Q", b, i); i += 8
        L, = struct.unpack_from("<I", b, i); i += 4
        acts = struct.unpack_from(f"<{L}H", b, i); i += 2 * L
        sc = struct.unpack_from(f"<{n}f", b, i); i += 4 * n
        i += 4 * n * aux
        a_seat = [p & 63 for p in pol].index(0)
        out[(deal, a_seat)] = (acts, sc)
    return out

runs = [(p, read(p)) for p in sys.argv[1:]]
base_p, base = runs[0]
for p, r in runs[1:]:
    print(f"== {base_p}  vs  {p}")
    same = 0
    for k in sorted(base):
        if k not in r:
            print(k, "missing"); continue
        a, b = base[k][0], r[k][0]
        if a == b:
            same += 1; d = "identical"
        else:
            d = next((j for j in range(min(len(a), len(b))) if a[j] != b[j]), min(len(a), len(b)))
            d = f"diverge at action {d}"
        print(f"deal {k[0]} a_seat {k[1]}: len {len(a)} vs {len(b)}, {d}; scores {base[k][1]} vs {r[k][1]}")
    print(f"identical games: {same}/{len(base)}")
