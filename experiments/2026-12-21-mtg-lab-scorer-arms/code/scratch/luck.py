"""Per chunk of self-play records: the value head at every decision, and the luck of every natural draw
(value with the drawn card minus the mean value over the cards the library could have given).
usage: luck.py SPDIR OUTDIR NET [max chunks] ; finished chunks are skipped."""
import sys, time; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from vlib import *
SP, OUT, net = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
top = int(sys.argv[4]) if len(sys.argv) > 4 else 10**9
OUT.mkdir(parents=True, exist_ok=True)
spec = json.loads((SP / "spec.json").read_text()); m = load_net(net, spec)
todo = [c.parent for c in sorted(SP.glob("c*/done")) if not (OUT / f"{c.parent.name}.npz").exists()][:top]
for ch in todo:
    t0 = time.time(); b = load_iteration(ch, spec); off = np.concatenate([[0], np.cumsum(b["nsp"])]).astype(np.int64)
    g, mv, obs, sp = b["game"].astype(np.int64), b["mover"].astype(np.int64), b["obs"], b["sp"].astype(np.int64)
    logs = [x for f in read_logs(ch) for x in f]; deal = np.array([x[0] for x in logs], np.uint64); score = np.array([x[2][0] for x in logs])
    v = value(m, obs, sp, b["nsp"].astype(np.int64)); t1 = time.time()
    # consecutive decisions of one seat in one game: a natural draw = my turn, a later turn, library one smaller
    o = np.lexsort((np.arange(len(g)), g * 2 + mv)); r1, r2 = o[:-1], o[1:]
    lib = obs[:, 49].astype(int); turn = obs[:, 0].astype(int)
    ev = (g[r1] * 2 + mv[r1] == g[r2] * 2 + mv[r2]) & (lib[r1] - lib[r2] == 1) & (turn[r2] > turn[r1]) & (obs[r2, 1] == 1)
    r1, r2 = r1[ev], r2[ev]
    rows, ids, cnt, wt, own, evid = [], [], [], [], [], []; bad = 0; keep = []
    for k, (p, q) in enumerate(zip(r1, r2)):
        x, y = sp[off[p]:off[p + 1]], sp[off[q]:off[q + 1]]
        lx, ly = x[x % SLOTS == 11], y[y % SLOTS == 11]
        cx, cy = np.bincount(lx // SLOTS, minlength=288), np.bincount(ly // SLOTS, minlength=288); d = cx - cy
        c = np.flatnonzero(d); pos = np.flatnonzero(y == (c[0] * SLOTS if len(c) else -1))
        if len(c) != 1 or d[c[0]] != 1 or len(pos) == 0:
            bad += 1; continue
        c = c[0]; alt = np.flatnonzero(cy); keep.append(k); e = len(keep) - 1
        for a in alt:
            if a == c: continue
            z = y.copy(); z[pos[0]] = a * SLOTS; j = np.flatnonzero(z == a * SLOTS + 11)[0]; z[j] = c * SLOTS + 11
            rows.append(q); ids.append(z); cnt.append(len(z)); wt.append(cy[a]); evid.append(e)
        own.append(cy[c] + 1)
    evid = np.array(evid); wt = np.array(wt, float); keep = np.array(keep); own = np.array(own, float)
    va = value(m, obs[np.array(rows)], np.concatenate(ids), np.array(cnt)); q = r2[keep]
    tot = np.bincount(evid, wt, minlength=len(keep)) + own; mean = (np.bincount(evid, wt * va, minlength=len(keep)) + own * v[q]) / tot
    np.savez(OUT / f"{ch.name}.npz", deal=deal, score=score, g=g.astype(np.int32), mv=mv.astype(np.int8), turn=turn.astype(np.int16), act=obs[:, 1], kind=b["kind"], v=v.astype(np.float32),
             dg=g[q].astype(np.int32), dmv=mv[q].astype(np.int8), dturn=turn[q].astype(np.int16), luck=(v[q] - mean).astype(np.float32))
    print(f"{ch.name}: {len(logs)} games {len(g)} decisions ({t1-t0:.0f}s), draws {len(keep)} (skipped {bad}), alternatives {len(rows)}; mean luck {np.mean(v[q]-mean):+.4f} sd {np.std(v[q]-mean):.4f}; {time.time()-t0:.0f}s", flush=True)
