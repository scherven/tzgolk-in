import sys, json, os
os.environ.setdefault("OMP_NUM_THREADS", "2"); os.environ.setdefault("VECLIB_MAXIMUM_THREADS", "2")
import numpy as np, torch
from pathlib import Path
torch.set_num_threads(2)
REPO = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in")
sys.path.insert(0, str(REPO / "selfplay/train")); sys.path.insert(0, str(REPO / "mtg/tools"))
from model import Net
from shards import load_iteration
from safetensors.torch import load_file
DN = REPO / "mtg/data.nosync"; LAB = DN / "lab"; W = LAB / "bridge2-scorer"
CFG = json.loads((DN / "runs/bridge-play/config.json").read_text())
ENT = np.fromfile(DN / "runs/bridge-play/entities.f32", np.float32).reshape(288, -1)
BASICS = ["Plains", "Island", "Swamp", "Mountain", "Forest"]
CARDS = json.loads((DN / "human/fdn-cards.json").read_text())
NAMES = sorted(c for c in CARDS if c not in BASICS) + BASICS       # columns of the deck matrices
VOC = {n: i + 1 for i, n in enumerate(sorted(CARDS))}              # the net's card ids
COL2VOC = np.array([VOC[n] for n in NAMES])
SLOTS = 14


def load_net(path, spec):
    m = Net(spec, width=256, blocks=6, head=128, residual=False, lead=False, styles=0, ids=True, ent_hidden=256, critic_dense=CFG.get("critic_dense", 0))
    sd = load_file(str(path))
    m.load_state_dict({**m.state_dict(), **sd})
    m.set_entities(ENT)
    return m.eval()


@torch.no_grad()
def value(m, obs, ids, cnt, batch=8192):
    """Public value of the mover (own expected score, -1..1). ids: flat sparse ids, cnt: how many per row."""
    n = len(obs); out = np.zeros(n, np.float32); off = np.concatenate([[0], np.cumsum(cnt)])
    for k in range(0, n, batch):
        e = min(n, k + batch); s = slice(off[k], off[e])
        row = np.repeat(np.arange(e - k), cnt[k:e])
        z = m.trunk(torch.from_numpy(np.ascontiguousarray(obs[k:e])), (torch.from_numpy(ids[s].astype(np.int64)), torch.from_numpy(row)))
        v = m.value2(torch.relu(m.value1(z)))
        out[k:e] = (0.5 * (v[:, 0] - v[:, 1])).numpy()
    return out


def decks_matrix(path):
    col = {c: i for i, c in enumerate(NAMES)}
    rows = [json.loads(l)["deck"] for l in open(path)]
    M = np.zeros((len(rows), len(NAMES)), np.uint8)
    for r, d in enumerate(rows):
        for c in d:
            M[r, col[c]] += 1
    return M


def lib_ids(M):
    """Sparse ids of a full library (slot 11) for each deck row: flat ids, counts."""
    r, c = np.nonzero(M)
    k = M[r, c].astype(int)
    return np.repeat(COL2VOC[c] * SLOTS + 11, k), M.sum(1).astype(int)


def pair_of(deal, n):
    a = (deal % n).astype(np.int64)
    b = ((a.astype(np.uint64) + np.uint64(1) + (deal // np.uint64(n)) % np.uint64(n - 1)) % np.uint64(n)).astype(np.int64)
    return a, b


def read_logs(d):
    """Game logs of one collect directory, in shard order: deal, policies, scores."""
    import zstandard, struct
    out = []
    for f in sorted(Path(d).glob("games-*.bin.zst")):
        buf = zstandard.ZstdDecompressor().stream_reader(open(f, "rb")).read()
        i = 0; g = []
        while i < len(buf):
            deal = struct.unpack_from("<Q", buf, i)[0]; n = buf[i + 8]; pol = buf[i + 9:i + 9 + n]; i += 9 + n + 8
            na = struct.unpack_from("<I", buf, i)[0]; i += 4 + 2 * na
            sc = struct.unpack_from("<" + "f" * n, buf, i); i += 4 * n
            g.append((deal, tuple(pol), sc))
        out.append(g)
    return out
