"""The disk-backed Games against a plain load of the same chunks."""
import sys, time
sys.path.insert(0, '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
import numpy as np, torch
import net_study as S
from shards import load_iteration, Ragged
from net_study_tokens import load_tokens, N_F
torch.set_num_threads(2)
spec, cpu = S.load_spec(), torch.device('cpu')
cs = [S.LAB / "sp-c08/c000", S.LAB / "sp-c08/c001"]
for first, n in ((0, 2000), (700, 600)):
    g = S.Games(cs, spec, cpu, first, n, True)
    B = [load_iteration(c, spec) for c in cs]
    game = np.concatenate([B[0]["game"], B[1]["game"] + 1000])
    sel = (game >= first) & (game < first + n)
    nl = np.concatenate([b["nlegal"] for b in B])
    obs = np.concatenate([b["obs"] for b in B])[sel]
    af = np.concatenate([b["afeat"] for b in B])[np.repeat(sel, nl)]
    rng = np.random.default_rng(0)
    rows = rng.integers(0, g.n, 5000)
    assert g.n == sel.sum() and (g.obs_np.take(rows) == obs[rows]).all() and (g.obs_np[:, 3:16] == obs[:, 3:16]).all() and (g.obs_np[:, 0] == obs[:, 0]).all()
    assert (g.obs_np[17] == obs[17]).all() and (g.obs_np[5:900] == obs[5:900]).all()
    mv = rng.integers(0, len(g.afeat.flat), 7000)
    assert (g.afeat.flat[mv] == af[mv]).all() and (g.afeat.flat[mv, 5] == af[mv, 5]).all() and (g.afeat.flat[100:140] == af[100:140]).all()
    assert (g.turn == obs[:, 0]).all() and (g.life == obs[:, [48, 72]].astype(int) - 20).all()
    r = torch.from_numpy(rows)
    ids, mask, (f, row, col), at = g.actions(rows, r)
    L = Ragged(af, nl[sel]); v, r2, c2, w = L.take(rows)
    assert (f.numpy() == v).all() and (row.numpy() == r2).all() and (col.numpy() == c2).all()
    t = load_tokens(g)
    f_all, id_all, n_all = [], [], []
    for c in cs:
        for s in sorted(c.glob("s[0-9]*")):
            n_all.append(np.fromfile(s / "tok.n.u16", np.uint16).astype(int)); id_all.append(np.fromfile(s / "tok.id.u16", np.uint16).astype(np.int16)); f_all.append(np.fromfile(s / "tok.f.i8", np.int8).reshape(-1, N_F))
    k = np.repeat(sel, np.concatenate(n_all))
    assert (t["f"].numpy() == np.concatenate(f_all)[k]).all() and (t["id"].numpy() == np.concatenate(id_all)[k]).all()
    st = S.Study(cpu); st.teacher(g)
    # speed of a batch from disk
    t0 = time.time()
    for i in range(20): g.o(rng.integers(0, g.n, 4096)); g.actions(rows[:4096], r[:4096])
    print(first, n, "rows", g.n, "ok;", round((time.time() - t0) / 20 * 1000, 1), "ms per batch", S.memory())
