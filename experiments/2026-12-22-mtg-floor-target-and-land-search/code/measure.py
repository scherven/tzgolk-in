"""See the record's Setup. usage: python measure.py DATA_DIR CRIT_DIR"""
import json, re, sys
from pathlib import Path
import numpy as np
REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "selfplay" / "train")); sys.path.insert(0, str(REPO / "mtg" / "tools"))
from shards import load_iteration
from ppo import margin_rel
from departures import vocab
data, crit = Path(sys.argv[1]), Path(sys.argv[2]); spec = json.loads((data / "spec.json").read_text()); V = vocab(spec)
db = json.loads((REPO / "mtg/phase.nosync/client/public/card-data.json").read_text(encoding="utf-8"))
db = db if isinstance(db, dict) else {c["name"]: c for c in db}
card = lambda n: db.get(n) or db.get(n.lower()) or {}
FIND = re.compile(r"draws? (a|two|three|x|that many) cards?|search your library|look at the top|scry|surveil|explore")
def finds(n):
    """By the card's rules text only (a first version matched "scry" in "scryfall_oracle_id": 286 of 287 cards; discarded).
    A spell: any sentence. A permanent: a sentence about entering, or an activated ability (it has a colon)."""
    c = card(n); types = (c.get("card_type") or {}).get("core_types") or []
    if "Land" in types: return False
    spell = "Instant" in types or "Sorcery" in types
    for s in re.split(r"[.\n]", re.sub(r"\([^)]*\)", "", (c.get("oracle_text") or "").lower())):
        if FIND.search(s) and (spell or "enters" in s or ":" in s): return True
    return False
finder = np.array([finds(n) for n in V])
print("cards", len(V), "with a way to find a land by text:", int(finder.sum()), [V[i] for i in np.flatnonzero(finder)])
G = {}
def add(name, applies, against, adv):
    g = G.setdefault(name, [[], [], 0]); g[0].append(adv[applies & ~against]); g[1].append(adv[applies & against])
games = 0
for d in sorted(data.glob("c[0-9][0-9][0-9]")):
    b = load_iteration(d, spec); nl = b["nlegal"].astype(np.int64); n = len(nl); off = np.r_[0, np.cumsum(nl)]; games += int(b["n_games"])
    sh = sorted(d.glob("s[0-9]*")); rd = lambda name, ty: np.concatenate([np.fromfile(s / name, ty) for s in sh])
    tn = rd("tok.n.u16", np.uint16).astype(np.int64); assert len(tn) == n, (len(tn), n)
    tid = rd("tok.id.u16", np.uint16); tf = rd("tok.f.i8", np.int8).reshape(-1, 26); ta = rd("tok.act.i8", np.int8).reshape(-1, 2); assert len(ta) == off[-1]
    toff = np.r_[0, np.cumsum(tn)]
    adv = margin_rel(b["score_rel"], b["n"]) - np.load(crit / f"{d.name}.npy"); af = b["afeat"]; act = b["act"].astype(np.int64); kind = b["kind"]; obs = b["obs"]
    A = {k: np.zeros(n, bool) for k in ("t", "t_dom", "pick_dom", "pick_small", "pick_small_ok", "ls", "ls_use", "ls_pass", "few")}
    # targets
    for i in np.flatnonzero((kind == 4) & (nl >= 2)):
        tg = ta[off[i]:off[i + 1], 1].astype(np.int64)
        if (tg < 0).any(): continue
        f = tf[toff[i] + tg]
        if not ((f[:, 0] == 1) & (f[:, 1] == 0) & (f[:, 19] & 1 == 1)).all(): continue
        if len(set(tg.tolist())) < 2: continue
        P, T, M, K = f[:, 5].astype(int), f[:, 6].astype(int), f[:, 22].astype(int), (f[:, 20].astype(int) & 127) | ((f[:, 21].astype(int) & 127) << 7)
        ge = (P[None] >= P[:, None]) & (T[None] >= T[:, None]) & (M[None] >= M[:, None]) & ((K[None] & K[:, None]) == K[:, None])
        gt = (P[None] > P[:, None]) | (T[None] > T[:, None]) | (M[None] > M[:, None]) | (K[None] != K[:, None])
        dom = (ge & gt).any(1); size = P + T; ok = ~dom
        A["t"][i] = True; A["t_dom"][i] = dom.any(); A["pick_dom"][i] = dom[act[i]]; A["pick_small"][i] = size[act[i]] < size.max()
        A["pick_small_ok"][i] = dom[act[i]] or size[act[i]] < size[ok].max()
    add("biggest", A["t"], A["pick_small"], adv); add("not dominated", A["t"] & A["t_dom"], A["pick_dom"], adv); add("biggest not dominated", A["t"], A["pick_small_ok"], adv)
    # land search
    cand = np.flatnonzero((kind == 0) & (obs[:, 1] == 1) & (obs[:, 432] == 0))
    for i in cand:
        f = tf[toff[i]:toff[i + 1]]
        mine = f[:, 1] == 1; land = f[:, 19] & 2 == 2
        if (mine & land & (f[:, 0] == 0)).any() or (mine & land & (f[:, 0] == 1) & (f[:, 4] == 1)).any(): continue
        rows = af[off[i]:off[i + 1]]; tk = ta[off[i]:off[i + 1], 0].astype(np.int64)
        play = ((rows[:, 2] == 1) | (rows[:, 3] == 1)) & (tk >= 0)
        if not play.any(): continue
        isf = np.zeros(len(rows), bool); isf[play] = finder[tid[toff[i] + tk[play]]]
        if not isf.any(): continue
        A["ls"][i] = True; A["few"][i] = int((mine & land & (f[:, 0] == 1)).sum()) <= 4; A["ls_use"][i] = isf[act[i]]; A["ls_pass"][i] = rows[act[i], 0] == 1
    add("find a land: use it or not", A["ls"], ~A["ls_use"], adv); add("find a land: use it or pass", A["ls"] & (A["ls_use"] | A["ls_pass"]), A["ls_pass"], adv)
    # added after the first result: the same with four lands or fewer on the battlefield
    add("find a land, 4 lands or fewer: use or not", A["ls"] & A["few"], ~A["ls_use"], adv); add("find a land, 4 lands or fewer: use or pass", A["ls"] & A["few"] & (A["ls_use"] | A["ls_pass"]), A["ls_pass"], adv)
    print(d.name, flush=True)
print("games", games)
print(f"{'rule':44s} {'comes up, a game':>17s} {'against, a game':>16s} {'share':>6s} {'with':>7s} {'against':>8s} {'with - against':>15s} {'2 s.e.':>7s}")
for k, (w, a, _) in G.items():
    w, a = np.concatenate(w), np.concatenate(a); se = np.sqrt(w.var() / max(len(w), 1) + a.var() / max(len(a), 1))
    print(f"{k:44s} {(len(w) + len(a)) / games:17.3f} {len(a) / games:16.3f} {100 * len(a) / max(len(w) + len(a), 1):5.0f}% {w.mean():+7.3f} {a.mean():+8.3f} {w.mean() - a.mean():+15.3f} {2 * se:7.3f}")
