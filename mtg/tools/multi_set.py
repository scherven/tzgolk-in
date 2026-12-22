#!/usr/bin/env python3.12
"""One play net on several sets at once: stands in for the mtg-play binary.

usage: MULTI_CONFIG=CONFIG.json python3.12 selfplay/train/ppo.py --bin mtg/tools/multi_set.py --run DIR --init WIDE.safetensors ...
       MULTI_CONFIG=CONFIG.json python3.12 mtg/tools/multi_set.py widen --net NET.safetensors --out WIDE.safetensors [--fill mean]
       MULTI_CONFIG=CONFIG.json python3.12 mtg/tools/multi_set.py narrow --net WIDE.safetensors --set set:DSK --out NET.safetensors
       ... multi_set.py spec | entities OUT | collect ... | arena ...      (what the trainer calls)

A process of the Rust play layer knows one set, and its action and card ids
count that set's cards. This script gives the trainer one card list, the union
of the sets' lists, and runs the binary once per set:
  spec, entities  the union's sizes and card table
  collect         splits the games over the sets, gives each its own copy of
                  the net (the rows of its cards, "narrow"), and writes the
                  records' ids back in the union's numbering
  arena           the same deals per set; the total and each set's result
Nothing is approximated: a set's copy scores every position exactly as the wide
net does, which --check verifies on the records (`collect --check 1`).

CONFIG: {"repo": REPO, "bin": MTG-PLAY, "cache": DIR,
         "sets": [{"format": "set:FDN", "decks": DECKS.jsonl, "share": 1}, ...]}
"share" weighs the split of games (default 1 each).

`widen` starts a wide net from a net of one set: that set's rows are kept and
the other cards get --fill (net_to_set.py). `narrow` is the opposite: the net
for one set, for rooms, viewers and arenas.

Limits: at most 8,183 cards in all (action ids are 16-bit). The format row of
the card table is zero, since one row can't describe several sets. Game logs
(games-*.bin.zst) keep each set's own ids, so replaying one needs its set.
Not for shared collect on other machines (they would run the plain binary).
"""
import argparse
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import numpy as np

CFG = json.loads(Path(os.environ["MULTI_CONFIG"]).read_text()) if "MULTI_CONFIG" in os.environ else {}
if CFG:
    sys.path.insert(0, str(Path(CFG["repo"]) / "mtg/tools"))
from net_to_set import LAYERS, card_list, carry  # noqa: E402
from safetensors import safe_open  # noqa: E402
from safetensors.numpy import save_file  # noqa: E402

FIRST, KINDS, ZONES = LAYERS["mtg-play"]
RUNNING: list = []


def stop(*_):
    for p in RUNNING:
        p.terminate()
    sys.exit(130)


class Sets:
    def __init__(self):
        a = argparse.Namespace(cache=CFG["cache"], names_bin=CFG.get("names_bin", CFG["repo"] + "/mtg/target.nosync/release/mtg-17l"), table_bin=CFG["bin"])
        self.sets = CFG["sets"]
        self.lists = {s["format"]: card_list(s["format"], a) for s in self.sets}
        names = sorted({n for l, _ in self.lists.values() for n in l if n}, key=lambda n: n.encode())
        self.names = [""] + names
        where = {n: i for i, n in enumerate(self.names)}
        dim = next(iter(self.lists.values()))[1].shape[1]
        self.table = np.zeros((len(self.names) + 1, dim), np.float32)  # last row: the (empty) format row
        self.to_wide = {}
        for f, (l, t) in self.lists.items():
            m = np.array([where[n] if n else 0 for n in l])
            old = self.table[m[1:]]
            if ((old != 0).any(1) & (old != t[1:]).any(1)).any():
                sys.exit(f"{f}: a shared card has another table row than in an earlier set")
            self.table[m[1:]] = t[1:]
            self.to_wide[f] = m
        if FIRST + KINDS * len(self.names) > 65535:
            sys.exit(f"{len(self.names)} cards: action ids are 16-bit, so at most {(65535 - FIRST) // KINDS} fit")
        self.game = "mtg-play:multi:" + "+".join(f.split(":")[1] for f in self.lists)

    def env(self, s: dict) -> dict:
        e = {k: v for k, v in os.environ.items() if k not in ("MTG_EVENTS", "MTG_HUMAN_POOLS", "MTG_DECK_MODEL")}
        return {**e, "MTG_FORMAT": s["format"], "MTG_HUMAN_DECKS": s["decks"]}

    def spec(self) -> dict:
        out = None
        for s in self.sets:
            r = subprocess.run([CFG["bin"], "spec"], env=self.env(s), capture_output=True, text=True)
            if r.returncode:
                sys.exit(f"{s['format']}: {r.stderr.strip()[-400:]}")
            x = json.loads(r.stdout)
            x.update(game=self.game, n_actions=FIRST + KINDS * len(self.names), n_sparse=ZONES * len(self.names))
            x["entity"].update(n_rows=len(self.names) + 1, context_row=len(self.names))
            x["action_groups"] = {}
            if out is not None and x != out:
                sys.exit(f"{s['format']}: its spec differs in {[k for k in x if x[k] != out[k]]}")
            out = x
        return out

    def narrow(self, sd: dict, meta: dict, fmt: str) -> tuple[dict, dict]:
        """The wide net's copy for one set: the rows of its cards, with the
        format row's (constant) contribution moved into the stem's bias."""
        m = self.to_wide[fmt]
        act = np.concatenate([np.arange(FIRST), (FIRST + KINDS * m[:, None] + np.arange(KINDS)).ravel()])
        out = {k: v.copy() for k, v in sd.items()}
        out["policy.weight"], out["policy.bias"] = sd["policy.weight"][act], sd["policy.bias"][act]
        if "sparse.weight" in sd:
            out["sparse.weight"] = sd["sparse.weight"][(ZONES * m[:, None] + np.arange(ZONES)).ravel()]
        h = np.maximum(sd["ent1.bias"], 0)  # the format row is zero
        with np.errstate(all="ignore"):
            out["stem.bias"] = sd["stem.bias"] + sd["ent_ctx.weight"] @ h + sd["ent_ctx.bias"]
        out["ent_ctx.weight"], out["ent_ctx.bias"] = np.zeros_like(sd["ent_ctx.weight"]), np.zeros_like(sd["ent_ctx.bias"])
        return out, {**meta, "game": f"mtg-play:{fmt}", "n_actions": str(len(act)), "n_sparse": str(ZONES * len(m)), "note": f"{meta.get('note', '')} [{fmt} part]"}

    def for_set(self, path: str, fmt: str, tmp: Path) -> str:
        """A net file as this set's binary can load it."""
        with safe_open(path, "np") as f:
            meta = f.metadata()
            if meta["game"] == f"mtg-play:{fmt}":
                return path
            sd = {k: f.get_tensor(k) for k in f.keys()}
        if meta["game"] == self.game:
            sd, meta = self.narrow(sd, meta, fmt)
        else:  # another set's own net: carried by card name
            src = meta["game"].partition(":")[2]
            a = argparse.Namespace(cache=CFG["cache"], names_bin=CFG.get("names_bin", CFG["repo"] + "/mtg/target.nosync/release/mtg-17l"), table_bin=CFG["bin"],
                                   to=fmt, fill="mean", forget=False, text="on", k=8, temp=0.1, seed=1)
            sd, meta, _ = carry(sd, meta, self.lists.get(src) or card_list(src, a), self.lists[fmt], a)
        out = tmp / f"{abs(hash((path, fmt))):x}.safetensors"
        save(sd, meta, out)
        return str(out)


def save(sd: dict, meta: dict, out: Path):
    t = out.with_name(out.name + ".tmp")
    save_file({k: np.ascontiguousarray(v) for k, v in sd.items()}, t, metadata=meta)
    os.replace(t, out)


def split(total: int, shares: list) -> list:
    c = np.floor(np.cumsum(shares) / sum(shares) * total + 1e-9).astype(int)
    return np.diff(np.concatenate([[0], c])).tolist()


def options(argv: list) -> dict:
    out, i = {}, 0
    while i < len(argv):
        k = argv[i]
        v = argv[i + 1] if i + 1 < len(argv) and not argv[i + 1].startswith("--") else None
        out[k] = v
        i += 1 if v is None else 2
    return out


def run_all(S: Sets, cmd: str, opts: dict, per_set: list, tmp: Path) -> list:
    """The binary once per set, at the same time, each with its share of the threads."""
    T = int(opts.get("--threads") or 12)
    RUNNING.clear()
    active = [(s, extra) for s, extra in zip(S.sets, per_set) if extra is not None]
    th = split(T, [1] * len(active)) if T >= len(active) else [1] * len(active)
    for (s, extra), t in zip(active, th):
        o = {**opts, **extra, "--threads": str(t)}
        for k in ("--net", "--past"):
            if o.get(k):
                o[k] = S.for_set(o[k], s["format"], tmp)
        for k in ("--a", "--b", "--opp"):
            if (o.get(k) or "").startswith("net:"):
                o[k] = "net:" + S.for_set(o[k][4:], s["format"], tmp)
        RUNNING.append(subprocess.Popen([CFG["bin"], cmd, *[x for k, v in o.items() for x in ([k] if v is None else [k, v])]],
                                        env=S.env(s), stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True))
    outs = [p.communicate() for p in RUNNING]
    for (s, _), p, (_, err) in zip(active, RUNNING, outs):
        if p.returncode:
            sys.exit(f"{s['format']}: {err[-1500:]}")
    return [(s, out) for (s, _), (out, _) in zip(active, outs)]


def collect(S: Sets, argv: list):
    o = options(argv)
    check = o.pop("--check", None)
    dst, games, seed = Path(o["--out"]), int(o.get("--games") or 1000), int(o.get("--seed") or 1)
    dst.mkdir(parents=True, exist_ok=True)
    n = split(games, [s.get("share", 1) for s in S.sets])
    t0 = time.time()
    with tempfile.TemporaryDirectory() as tmp:
        parts = [dst / f"_set{i}" for i in range(len(S.sets))]
        for p in parts:
            shutil.rmtree(p, ignore_errors=True)
        run_all(S, "collect", o, [{"--games": str(k), "--out": str(p), "--seed": str(seed * 31 + i)} if k else None for i, (k, p) in enumerate(zip(n, parts))], Path(tmp))
    done, by = [], {}
    for i, (s, p) in enumerate(zip(S.sets, parts)):
        if not (p / "done").exists():
            continue
        m = S.to_wide[s["format"]].astype(np.int64)
        for shard in sorted(p.glob("s[0-9]*")):
            a = np.fromfile(shard / "legal.u16", np.uint16).astype(np.int64)
            c = a >= FIRST
            v, k = np.divmod(a[c] - FIRST, KINDS)
            a[c] = FIRST + KINDS * m[v] + k
            a.astype(np.uint16).tofile(shard / "legal.u16")
            for name in ("sp.u32", "hsp.u32"):
                v, z = np.divmod(np.fromfile(shard / name, np.uint32).astype(np.int64), ZONES)
                (ZONES * m[v] + z).astype(np.uint32).tofile(shard / name)
            os.replace(shard, dst / f"s{100 * (i + 1) + int(shard.name[1:]):03d}")
        for g in p.glob("games-*.bin.zst"):
            os.replace(g, dst / f"games-{i + 1}{g.name[6:]}")
        if (p / "notes.jsonl").exists():
            with open(dst / "notes.jsonl", "a") as f:
                f.write((p / "notes.jsonl").read_text())
        d = json.loads((p / "done").read_text())
        done.append(d)
        by[s["format"]] = {"games": d["games"], "records": d["records"]}
        shutil.rmtree(p)
    r = dict(done[0], games=sum(d["games"] for d in done), records=sum(d["records"] for d in done), secs=time.time() - t0, by_set=by)
    r["games_per_s"] = r["games"] / r["secs"]
    for k in ("opp_games", "explore_games", "start_games", "plan_games", "plan_forced"):
        r[k] = sum(d.get(k, 0) for d in done)
    w = [max(1, d.get("opp_games", 0)) for d in done]
    for k in ("opp_margin", "opp_seat_margin"):
        r[k] = float(np.average([d.get(k, 0.0) for d in done], weights=w))
    r["style_seats"] = [sum(d["style_seats"][0] for d in done)]
    if check:
        r["check"] = parity(S, dst, o["--net"])
    (dst / "done.tmp").write_text(json.dumps(r))
    os.replace(dst / "done.tmp", dst / "done")
    print(json.dumps(r))


def parity(S: Sets, d: Path, net: str) -> dict:
    """The wide net in PyTorch on the wide records, against the log-probabilities the sets' binaries recorded."""
    sys.path.insert(0, CFG["repo"] + "/selfplay/train")
    import torch
    from model import Net
    from safetensors.torch import load_file
    from shards import Ragged, load_iteration
    spec = S.spec()
    b = load_iteration(d, spec)
    sd = load_file(net)
    m = Net(spec, width=sd["stem.bias"].shape[0], blocks=sum(k.endswith(".ln.bias") for k in sd), head=sd["value1.bias"].shape[0], critic_dense=64)
    m.load_state_dict(sd, strict=False)
    m.set_entities(S.table)
    sp, lg, af = Ragged(b["sp"], b["nsp"]), Ragged(b["legal"].astype(np.int64), b["nlegal"]), Ragged(np.arange(len(b["legal"])), b["nlegal"])
    worst = 0.0
    rows = np.arange(len(b["act"]))
    with torch.no_grad():
        for r in np.array_split(rows, max(1, len(rows) // 1000)):
            v, sr, _, _ = sp.take(r)
            l, row, col, w = lg.take(r)
            ids, mask = torch.zeros(len(r), w, dtype=torch.long), torch.zeros(len(r), w, dtype=torch.bool)
            ids[row, col], mask[row, col] = torch.from_numpy(l), True
            z = m.trunk(torch.from_numpy(b["obs"][r]), (torch.from_numpy(v), torch.from_numpy(sr)))
            lp = torch.log_softmax(m.policy_logits(z, ids, mask, (torch.from_numpy(b["afeat"][af.take(r)[0]]), torch.from_numpy(row), torch.from_numpy(col))), 1)
            worst = max(worst, float((lp[torch.arange(len(r)), torch.from_numpy(b["act"][r])] - torch.from_numpy(b["logp"][r])).abs().max()))
    return {"decisions": len(rows), "largest_logp_difference": worst}


def arena(S: Sets, argv: list):
    o = options(argv)
    deals = split(int(o.get("--deals") or 200), [s.get("share", 1) for s in S.sets])
    with tempfile.TemporaryDirectory() as tmp:
        res = run_all(S, "arena", o, [{"--deals": str(k)} if k else None for k in deals], Path(tmp))
    rs = [(s["format"], json.loads(out.strip().splitlines()[-1])) for s, out in res]
    g = np.array([r["games"] for _, r in rs], float)
    mean = lambda k: float((g * [r[k] for _, r in rs]).sum() / g.sum())  # noqa: E731
    ci = lambda k: float(np.sqrt(((g * [r[k] for _, r in rs]) ** 2).sum()) / g.sum())  # noqa: E731
    print(json.dumps({**rs[0][1], "a": o["--a"], "b": o["--b"], "deals": sum(deals), "games": int(g.sum()), "win": mean("win"), "win_ci95": ci("win_ci95"),
                      "margin": mean("margin"), "margin_ci95": ci("margin_ci95"), "by_set": {f: [round(r["win"], 4), round(r["win_ci95"], 4), r["games"]] for f, r in rs}}))


def main():
    if not CFG or len(sys.argv) < 2 or sys.argv[1] in ("-h", "--help"):
        print(__doc__)
        return
    for s in (signal.SIGTERM, signal.SIGINT):
        signal.signal(s, stop)
    cmd, argv = sys.argv[1], sys.argv[2:]
    S = Sets()
    if cmd == "spec":
        print(json.dumps(S.spec()))
    elif cmd == "entities":
        S.table.tofile(argv[0] + ".tmp")
        os.replace(argv[0] + ".tmp", argv[0])
    elif cmd == "collect":
        collect(S, argv)
    elif cmd == "arena":
        arena(S, argv)
    elif cmd in ("widen", "narrow"):
        ap = argparse.ArgumentParser()
        ap.add_argument("--net", required=True)
        ap.add_argument("--out", type=Path, required=True)
        ap.add_argument("--set")
        ap.add_argument("--fill", default="mean")
        a = ap.parse_args(argv)
        with safe_open(a.net, "np") as f:
            meta, sd = f.metadata(), {k: f.get_tensor(k) for k in f.keys()}
        if cmd == "narrow":
            sd, meta = S.narrow(sd, meta, a.set)
        else:
            src = meta["game"].partition(":")[2]
            c = argparse.Namespace(to=S.game.partition(":")[2], fill=a.fill, forget=False, text="on", k=8, temp=0.1, seed=1)
            sd, meta, facts = carry(sd, meta, S.lists[src], (S.names, S.table[:-1]), c)
            print(json.dumps(facts))
        save(sd, meta, a.out)
    else:
        sys.exit(f"multi_set.py: no command {cmd!r}")


if __name__ == "__main__":
    main()
