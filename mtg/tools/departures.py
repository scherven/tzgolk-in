#!/usr/bin/env python3
"""Where does search overrule the play net? (NEXT_BRIDGE_IDEAS.md idea 2)

Reads search-guided collect output (`mtg-play collect --search ...,play=net`),
runs the net on every searched decision, and breaks the departures (search's
best move != the net's top move) down by decision kind, move class, phase,
turn and card.

usage: python mtg/tools/departures.py --data DIR --state STATE.pt --bin MTG_PLAY
       [--net NET.safetensors] [--conf 0.9] [--out DIR]

DIR holds collect chunks (each a folder with s*/ shards). Writes
departures.json (every searched row, decoded) and departures.md (tables).

Action ids (mtg/ai/src/play.rs `assign_ids`): 0 = pass priority; 1..63 =
positional (unnamed); 64 + card * 8 + kind = an action about one card, kind
0 land, 1 cast, 2 activate, 3 target own, 4 target opponent's, 5 attack
with, 6 block with, 7 select. Card ids follow the game's vocabulary: ""
then the sorted FDN card list with basics (mtg/room/src/vocab.rs), rebuilt
here from the card names in a pod log and checked against the spec.
"""
import argparse, collections, glob, json, sys
from pathlib import Path

import numpy as np
import torch

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "selfplay/train"))
import expert  # noqa: E402
from shards import load_iteration  # noqa: E402

N_POS, N_SEM = 64, 8
SEM = ["land", "cast", "activate", "target-own", "target-opp", "attack", "block", "select"]
PHASES = ["Untap", "Upkeep", "Draw", "Main1", "BeginCombat", "Attackers", "Blockers",
          "FirstStrike", "Damage", "EndCombat", "Main2", "End", "Cleanup"]


def vocab(spec):
    names = set()
    for f in glob.glob(str(REPO / "mtg/data.nosync/bridge/final/pod-*.jsonl")):
        for line in open(f):
            for seat in json.loads(line)["packs"]:
                for pack in seat:
                    names.update(pack)
    names |= {"Plains", "Island", "Swamp", "Mountain", "Forest"}
    v = [""] + sorted(names)
    if len(v) + 1 != spec["entity"]["n_rows"]:
        sys.exit(f"vocab rebuild gives {len(v)} names, spec has {spec['entity']['n_rows'] - 1}")
    return v


def decode(i, V):
    if i == 0:
        return ("pass", "")
    if i < N_POS:
        return ("other", "")
    c, k = divmod(i - N_POS, N_SEM)
    return (SEM[k], V[c] if c < len(V) else f"?{c}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", required=True)
    ap.add_argument("--state", required=True)
    ap.add_argument("--bin", required=True)
    ap.add_argument("--net", help="the net the data was collected with (checked by parity)")
    ap.add_argument("--conf", type=float, default=0.9)
    ap.add_argument("--out")
    ap.add_argument("--device", default="cpu")
    a = ap.parse_args()
    data, out = Path(a.data), Path(a.out or a.data)
    spec = json.loads(expert.run_bin([a.bin, "spec"]))
    V = vocab(spec)
    expert.ENT_ROWS = expert.entity_table(a.bin, out / "entities.f32", spec)
    st = torch.load(a.state, weights_only=False, map_location="cpu")
    model = expert.build(spec, st, a.device)
    chunks = sorted(p for p in data.iterdir() if p.is_dir() and any(p.glob("s*")))
    parts = [load_iteration(d, spec) for d in chunks]
    D = expert.Data(parts, spec, 0.0, a.device)
    b, off = D.b, D.legal.off
    print(f"{len(chunks)} chunks, {D.n} decisions, {int(b['hastgt'].sum())} searched; parity {D.stats(model)['parity_max_abs']:.2e}")

    rows = []
    srch = np.nonzero(b["hastgt"].astype(bool))[0]
    with torch.no_grad():
        for rs in np.array_split(srch, len(srch) // 4096 + 1):
            if len(rs) == 0:
                continue
            lp, _, v, _ = D.fwd(model, rs)
            p = lp.exp().cpu().numpy()
            for j, i in enumerate(rs):
                n = int(b["nlegal"][i]); ids = b["legal"][off[i]:off[i] + n]; tgt = b["target"][off[i]:off[i] + n]
                net_top, s_best = int(p[j, :n].argmax()), int(tgt.argmax())
                obs = b["obs"][i]
                rows.append({
                    "game": int(b["game"][i]), "kind": spec["kind_names"][int(b["kind"][i])] if int(b["kind"][i]) < len(spec["kind_names"]) else str(int(b["kind"][i])),
                    "turn": int(obs[0]), "mine": bool(obs[1]), "phase": PHASES[int(np.argmax(obs[3:16]))] if obs[3:16].any() else "?",
                    "n": n, "net": decode(int(ids[net_top]), V), "search": decode(int(ids[s_best]), V),
                    "p_net_top": float(p[j, net_top]), "p_net_of_search": float(p[j, s_best]),
                    "t_search": float(tgt[s_best]), "t_of_net": float(tgt[net_top]),
                    "depart": net_top != s_best, "conf": bool(tgt[s_best] >= a.conf)})
    (out / "departures.json").write_text(json.dumps(rows))
    report(rows, out / "departures.md", a.conf)


def report(rows, path, conf):
    md = []
    C = [r for r in rows if r["conf"] and r["n"] > 1]
    dep = [r for r in C if r["depart"]]
    md += [f"# Search departures from the net", "",
           f"Searched decisions with more than one legal move: {sum(r['n'] > 1 for r in rows)}; confident (search's best ≥ {conf}): {len(C)}; "
           f"the search departs from the net's top move on {len(dep)} ({len(dep) / max(1, len(C)):.1%}).", "",
           "\"Mass moved\" is the search's probability on its move minus its probability on the net's move, summed: "
           "how much policy the departures in a row would shift.", ""]

    def table(title, key, rows_, top=None):
        g = collections.defaultdict(lambda: [0, 0, 0.0])
        for r in rows_:
            k = key(r); g[k][0] += 1
            if r["depart"]:
                g[k][1] += 1; g[k][2] += r["t_search"] - r["t_of_net"]
        items = sorted(g.items(), key=lambda kv: -kv[1][2])[:top]
        md.extend([f"## {title}", "", "| | decisions | departs | rate | mass moved |", "|---|---|---|---|---|"])
        md.extend(f"| {k} | {n} | {d} | {d / n:.1%} | {m:.1f} |" for k, (n, d, m) in items)
        md.append("")

    table("By decision kind", lambda r: r["kind"], C)
    table("By phase (whose turn)", lambda r: f"{r['phase']} ({'mine' if r['mine'] else 'theirs'})", C, 16)
    table("By turn", lambda r: f"{min(r['turn'], 12):>2}{'+' if r['turn'] >= 12 else ''}", C)
    tr = lambda r: f"{r['net'][0]} → {r['search'][0]}"
    table("Net's move class → search's move class (departures only; the rate column is meaningless here)", tr, dep, 20)
    # Named card mistakes: what the net does that search undoes, and what search adds.
    for title, f in (("Cards the net plays where search does something else", lambda r: r["net"][1] and r["net"][0] in ("cast", "activate", "land") and f"{r['net'][0]} {r['net'][1]} → {r['search'][0]}"),
                     ("Cards search plays where the net does something else", lambda r: r["search"][1] and r["search"][0] in ("cast", "activate", "land") and f"{r['search'][0]} {r['search'][1]} (net: {r['net'][0]})"),
                     ("Combat: attacks and blocks that differ", lambda r: r["kind"] in ("attack", "block") and f"{r['kind']}: net {r['net'][0]} {r['net'][1]} → search {r['search'][0]} {r['search'][1]}")):
        g = collections.Counter(); m = collections.defaultdict(float)
        for r in dep:
            k = f(r)
            if k:
                g[k] += 1; m[k] += r["t_search"] - r["t_of_net"]
        md.extend([f"## {title}", "", "| | departures | mass moved |", "|---|---|---|"])
        md.extend(f"| {k} | {n} | {m[k]:.1f} |" for k, n in sorted(g.items(), key=lambda kv: -m[kv[0]])[:25])
        md.append("")
    path.write_text("\n".join(md))
    print("\n".join(md[:40]))


if __name__ == "__main__":
    main()
