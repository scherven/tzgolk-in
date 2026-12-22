"""Read training shards written by `selfplay/src/records.rs` (one directory per
thread under an iteration directory). Game-agnostic: shapes come from the spec.
"""

from __future__ import annotations

from pathlib import Path

import numpy as np


def _read(d: Path, name: str, dtype, shape_tail=(), rows=None):
    a = np.fromfile(d / name, dtype=dtype)
    if shape_tail:
        if 0 in shape_tail:  # e.g. a game with no aux targets
            return np.zeros((rows, *shape_tail), dtype=dtype)
        a = a.reshape(-1, *shape_tail)
    return a


def load_shard(d: Path, spec: dict) -> dict:
    P, A = spec["max_players"], len(spec["aux_names"])
    N = len(np.fromfile(d / "act.u16", dtype=np.uint16))
    b = {
        "obs": _read(d, "obs.u8", np.uint8, (spec["d_obs"],), rows=N),
        "hid": _read(d, "hid.u8", np.uint8, (spec["d_hidden"],), rows=N),
        "nlegal": _read(d, "nlegal.u16", np.uint16).astype(np.int64),
        "legal": _read(d, "legal.u16", np.uint16),
        "act": _read(d, "act.u16", np.uint16).astype(np.int64),
        "logp": _read(d, "logp.f32", np.float32),
        "game": _read(d, "game.u32", np.uint32).astype(np.int64),
        "mover": _read(d, "mover.u8", np.uint8).astype(np.int64),
        "kind": _read(d, "kind.u8", np.uint8),
        "base": _read(d, "base.f32", np.float32, (P,)),
        "gscore": _read(d, "gscore.f32", np.float32, (P,)),
        "gaux": _read(d, "gaux.f32", np.float32, (P, A), rows=len(np.fromfile(d / "gn.u8", dtype=np.uint8))),
        "gn": _read(d, "gn.u8", np.uint8).astype(np.int64),
    }
    if spec.get("n_sparse", 0) > 0:
        b["nsp"] = _read(d, "nsp.u16", np.uint16).astype(np.int64)
        b["sp"] = _read(d, "sp.u32", np.uint32).astype(np.int64)
        b["nhsp"] = _read(d, "nhsp.u16", np.uint16).astype(np.int64)
        b["hsp"] = _read(d, "hsp.u32", np.uint32).astype(np.int64)
        assert b["nsp"].sum() == len(b["sp"]) and b["nhsp"].sum() == len(b["hsp"]), f"{d}: sparse counts disagree"
        assert len(b["sp"]) == 0 or b["sp"].max() < spec["n_sparse"], f"{d}: sparse id out of range"
        assert len(b["hsp"]) == 0 or b["hsp"].max() < spec["n_sparse"], f"{d}: hidden sparse id out of range"
    if (d / "style.u8").exists():
        b["style"] = _read(d, "style.u8", np.uint8).astype(np.int64)
    if (d / "hastgt.u8").exists():
        b["hastgt"] = _read(d, "hastgt.u8", np.uint8).astype(bool)
        b["target"] = _read(d, "target.f32", np.float32)
        assert len(b["target"]) == len(b["legal"]), f"{d}: search targets don't match the legal ids"
    if spec.get("d_action", 0) > 0:
        b["afeat"] = _read(d, "afeat.u8", np.uint8, (spec["d_action"],))
        assert len(b["afeat"]) == len(b["legal"]), f"{d}: action features don't match the legal ids"
    n = len(b["act"])
    for k in ("obs", "hid", "nlegal", "logp", "game", "mover", "kind", "base"):
        assert len(b[k]) == n, f"{d}: {k} has {len(b[k])} rows, act has {n}"
    assert b["nlegal"].sum() == len(b["legal"]), f"{d}: legal ids don't match nlegal"
    g = len(b["gn"])
    assert len(b["gscore"]) == g and len(b["gaux"]) == g, f"{d}: per-game arrays disagree"
    assert n == 0 or b["game"].max() < g, f"{d}: record points past the last game"
    return b


def load_iteration(d: Path, spec: dict) -> dict:
    """All shards of one iteration, with game indices made unique and the
    per-game arrays expanded to per-record, relative-seat arrays."""
    parts = [load_shard(s, spec) for s in sorted(d.glob("s[0-9]*"))]
    P = spec["max_players"]
    out = {k: [] for k in ("obs", "hid", "nlegal", "legal", "act", "logp", "game", "mover", "kind", "base",
                           "score_rel", "aux_rel", "n")}
    goff = 0
    for b in parts:
        g = b["game"]
        n = b["gn"][g]
        # Relative seat r of the mover's view = absolute (mover + r) mod n.
        r = np.arange(P)[None, :]
        absr = (b["mover"][:, None] + r) % np.maximum(n[:, None], 1)
        present = r < n[:, None]
        score_rel = np.where(present, b["gscore"][g[:, None], absr], 0.0).astype(np.float32)
        aux_rel = np.where(present[:, :, None], b["gaux"][g[:, None], absr], 0.0).astype(np.float32)
        for k in ("obs", "hid", "nlegal", "legal", "act", "logp", "mover", "kind", "base",
                  "nsp", "sp", "nhsp", "hsp", "afeat", "hastgt", "target", "style"):
            if k in b:
                out.setdefault(k, []).append(b[k])
        out["game"].append(g + goff)
        out["score_rel"].append(score_rel)
        out["aux_rel"].append(aux_rel)
        out["n"].append(n)
        goff += len(b["gn"])
    res = {k: np.concatenate(v) for k, v in out.items()}
    res["n_games"] = goff
    return res


def concat_iterations(bs: list[dict]) -> dict:
    """Several load_iteration results as one (a replay window); game
    indices are made unique."""
    out, goff = {}, 0
    for b in bs:
        for k, v in b.items():
            if k == "n_games":
                continue
            out.setdefault(k, []).append(v + goff if k == "game" else v)
        goff += b["n_games"]
    res = {k: np.concatenate(v) for k, v in out.items()}
    res["n_games"] = goff
    return res


class Ragged:
    """Variable-length rows stored flat (CSR): row i is
    flat[off[i]:off[i] + count[i]]. Gathers a minibatch of rows at a time,
    so nothing is ever padded to the longest row of the whole iteration."""

    def __init__(self, flat: np.ndarray, count: np.ndarray):
        self.flat, self.count = flat, count
        self.off = np.concatenate([[0], np.cumsum(count)]).astype(np.int64)

    def take(self, rows: np.ndarray):
        """-> (values, row, col, width): the rows' items in order, each
        item's row within the minibatch and position within its row, and
        the longest row's length."""
        c = self.count[rows]
        row = np.repeat(np.arange(len(rows)), c)
        col = np.arange(int(c.sum())) - np.repeat(np.cumsum(c) - c, c)
        return self.flat[np.repeat(self.off[rows], c) + col], row, col, int(c.max()) if len(c) else 0

    def first(self, k: np.ndarray) -> np.ndarray:
        """Item k[i] of every row i (e.g. the action taken)."""
        return self.flat[self.off[:-1] + k]


class DevRagged:
    """A Ragged held on a torch device: `take` gathers a minibatch there, so
    training copies the iteration once instead of every minibatch. Sizes
    come from the counts kept on the host, so nothing waits for the device.
    Same values as Ragged.take, as tensors."""

    def __init__(self, r: Ragged, dev):
        import torch
        self._t = torch
        self.count_np = r.count
        self.flat = torch.from_numpy(np.ascontiguousarray(r.flat)).to(dev)
        self.off = torch.from_numpy(r.off).to(dev)
        self.count = torch.from_numpy(np.ascontiguousarray(r.count, dtype=np.int64)).to(dev)
        self.dev = dev

    def take(self, rows_np: np.ndarray, rows):
        """rows_np: the minibatch's row indices (host); rows: the same on
        the device. -> (values, row, col, width) like Ragged.take."""
        t = self._t
        c_np = self.count_np[rows_np]
        total = int(c_np.sum())
        width = int(c_np.max()) if len(c_np) else 0
        c = self.count[rows]
        row = t.repeat_interleave(t.arange(len(rows_np), device=self.dev), c, output_size=total)
        col = t.arange(total, device=self.dev) - t.repeat_interleave(t.cumsum(c, 0) - c, c, output_size=total)
        vals = self.flat[t.repeat_interleave(self.off[rows], c, output_size=total) + col]
        return vals, row, col, width
