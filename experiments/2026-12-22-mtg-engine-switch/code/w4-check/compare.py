"""compare.py SPEC DIR [DIR2]: what `collect` wrote, read as the trainer reads it, checked against the game log and its
`stats`, and (with DIR2) against another run of the same games, game by game, byte by byte, whatever the order."""
import collections, hashlib, json, struct, sys
from pathlib import Path
import numpy as np
import zstandard
sys.path.insert(0, "/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train")
from shards import load_iteration

spec = json.load(open(sys.argv[1]))
ROWS = ("obs", "hid", "nlegal", "act", "logp", "mover", "kind", "base", "score_rel", "style", "nsp", "nhsp", "hastgt")
FLAT = {"legal": "nlegal", "afeat": "nlegal", "target": "nlegal", "sp": "nsp", "hsp": "nhsp"}


def log_games(p):
    f = zstandard.ZstdDecompressor().stream_reader(open(p, "rb"), read_across_frames=True).read()
    at, out = 0, {}
    while at < len(f):
        deal, n = struct.unpack_from("<QB", f, at); at += 9
        wide, n = n >> 7, n & 127
        pol = tuple(divmod(x, 16) if wide else divmod(x, 64) for x in f[at:at + n]); at += n
        tag, k = struct.unpack_from("<QI", f, at); at += 12
        acts = f[at:at + 2 * k]; at += 2 * k
        score = struct.unpack_from(f"<{n}f", f, at); at += 4 * n
        assert (deal, tag) not in out, "a game twice"
        out[deal, tag] = (pol, k, hashlib.md5(acts).hexdigest(), score)
    return out


def load(d):
    b = load_iteration(d, spec)
    cut = {k: np.concatenate([[0], np.cumsum(b[c])]) for k, c in FLAT.items() if k in b and c in b}
    games = collections.Counter(); facts = []; logps = {}
    order = np.flatnonzero(np.diff(b["game"], prepend=-1))
    ends = np.append(order[1:], len(b["act"]))
    assert len(set(b["game"][order])) == len(order), "a game's rows lie apart"
    for i, j in zip(order, ends):
        h = hashlib.md5()
        for k in ROWS:
            if k in b and k != "logp": h.update(k.encode() + b[k][i:j].tobytes())
        for k, c in cut.items():
            h.update(k.encode() + b[k][c[i]:c[j]].tobytes())
        games[h.hexdigest()] += 1; logps[h.hexdigest()] = b["logp"][i:j]
        m = b["mover"][i:j]
        s = b["score_rel"][i:j]
        abs0 = np.where(m == 0, s[:, 0], s[:, 1])
        assert (abs0 == abs0[0]).all() and (s[:, 0] == -s[:, 1]).all(), "rewards of one game disagree"
        facts.append((float(abs0[0]), j - i, set(m.tolist())))
    act_ok = (b["act"] < b["nlegal"]).all()
    sp = b["legal"]
    print(d.name, "rows", len(b["act"]), "games with rows", len(order), "of", b["n_games"], "act in range", act_ok, "legal max", int(sp.max()), "of", spec["n_actions"],
          "movers", collections.Counter(b["mover"].tolist()), "kinds", dict(sorted(collections.Counter(b["kind"].tolist()).items())),
          "styles", dict(collections.Counter(b.get("style", np.zeros(1)).tolist())), "logp>0:", int((b["logp"] > 1e-6).sum()), "nan", int(np.isnan(b["logp"]).sum()))
    assert act_ok and int(sp.max()) < spec["n_actions"] and (b["nlegal"] >= 1).all()
    print("   nlegal=1 rows", int((b["nlegal"] == 1).sum()))
    # what the trainer sees at the end agrees with the life totals? obs is opaque: compare with stats below
    return games, facts, logps


def check(d):
    games, facts, logps = load(d)
    log = log_games(d / "games-00.bin.zst")
    if (d / "games-01.bin.zst").exists():
        log.update(log_games(d / "games-01.bin.zst"))
    st = [json.loads(l) for l in open(d / "stats.jsonl")] if (d / "stats.jsonl").exists() else []
    print("   log", len(log), "stats", len(st), "scores", collections.Counter(x[3] for x in log.values()), "shard scores", collections.Counter(f[0] for f in facts))
    if len(facts) == len(log):
        assert collections.Counter(f[0] for f in facts) == collections.Counter(x[3][0] for x in log.values())
    bad = 0
    for s in st:
        q = s["game"]
        assert not s.get("unfinished"), s
        key = next((k for k in log if k[0] == s.get("deal") and k[1] == s.get("tag", k[1])), None)
        if key is None: continue
        want = {0: (1, -1), 1: (-1, 1), None: (0, 0)}[q["winner"]]
        bad += tuple(log[key][3]) != want or tuple(s["scores"]) != want or list(s["policies"]) != [x[1] if x[1] < 4 and x[0] >= 0 else x for x in log[key][0]]
    if st: print("   stats line:", json.dumps(st[0])[:900]); print("   winner against score:", bad, "wrong; ends", collections.Counter(s["game"].get("end") for s in st))
    return games, log, logps


sys.path.insert(0, "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools")
def tools(d):
    import game_length_check, run_analyze
    rows = [json.loads(l) for l in open(d / "stats.jsonl")]
    print("   game_length_check:", json.dumps(game_length_check.summarize(rows))[:900]); print("   run_analyze:", json.dumps(run_analyze.aggregate("play", rows, "antikythera"))[:600])


a = check(Path(sys.argv[2])); tools(Path(sys.argv[2]))
if len(sys.argv) > 3:
    b = check(Path(sys.argv[3]))
    # (a net's numbers may differ in the last digits with the size of the batch it saw)
    print("largest difference of a log-probability:", max((float(np.abs(a[2][k] - b[2][k]).max()) for k in a[2] if k in b[2]), default=None), "in", sum((a[2][k] != b[2][k]).any() for k in a[2] if k in b[2]), "games")
    print("same rows but for logp, by game:", a[0] == b[0], "| same log:", a[1] == b[1], "| only in one:", sum(((a[0] - b[0]) + (b[0] - a[0])).values()), len(set(a[1].items()) ^ set(b[1].items())))
    n = [sorted(l for p in [Path(x) / "notes.jsonl"] if p.exists() for l in open(p)) for x in sys.argv[2:4]]
    print("same notes:", n[0] == n[1], len(n[0]))
