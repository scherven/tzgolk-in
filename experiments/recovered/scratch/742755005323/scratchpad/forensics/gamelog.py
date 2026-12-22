"""Read selfplay game logs (iNNNNN.bin.zst) without replaying them."""
import io, struct
import numpy as np, zstandard

def read(path, n_aux=0, actions=False):
    buf = zstandard.ZstdDecompressor().stream_reader(open(path, "rb")).read()
    i, out = 0, []
    while i < len(buf):
        deal, n = struct.unpack_from("<QB", buf, i); i += 9
        pol = tuple(buf[i:i + n]); i += n
        tag, na = struct.unpack_from("<QI", buf, i); i += 12
        acts = np.frombuffer(buf, "<u2", na, i) if actions else na; i += 2 * na
        sc = struct.unpack_from(f"<{n}f", buf, i); i += 4 * n
        i += 4 * n * n_aux
        out.append((deal, pol, tag, acts, sc))
    return out

def pair(deal, n):
    a = deal % n
    return a, (a + 1 + (deal // n) % (n - 1)) % n
