"""Read self-play shards (`src/record.rs`) as numpy, without copying them.

Each replay directory holds `schema.json` and `*.wsr` shards of fixed-size
records, or their compressed form `*.wsz` (train/wsz.py), read the same way. `Window` memory-maps the newest records across directories (newest
directory first) up to a cap and samples batches from them.
"""

from __future__ import annotations

import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

from wsz import WszShard, wsz_games

MAGIC = int.from_bytes(b"WSR1", "little")


def load_schema(d: Path) -> dict:
    return json.loads((Path(d) / "schema.json").read_text())


def splitmix64(x: np.ndarray) -> np.ndarray:
    """Vectorized splitmix64 finalizer over uint64 (wrapping arithmetic): a
    deterministic hash used to pick games and positions without an RNG."""
    x = np.asarray(x, dtype=np.uint64)
    with np.errstate(over="ignore"):
        z = x + np.uint64(0x9E3779B97F4A7C15)
        z = (z ^ (z >> np.uint64(30))) * np.uint64(0xBF58476D1CE4E5B9)
        z = (z ^ (z >> np.uint64(27))) * np.uint64(0x94D049BB133111EB)
        return z ^ (z >> np.uint64(31))


def complete_records(path: Path, rs: int, games: list | None = None) -> int:
    """Records in `path` that belong to complete games (mirrors record::repair,
    read-only: self-play may be appending to the file right now). If `games`
    is a list, (first record, records in game, uid) is appended per game."""
    if Path(path).suffix == ".wsz":
        return wsz_games(path, games)
    n = path.stat().st_size // rs
    if n == 0:
        return 0
    mm = np.memmap(path, dtype=np.uint8, mode="r", shape=(n, rs))
    i = 0
    good = 0
    while i < n:
        h = mm[i]
        if int(h[0:4].view("<u4")[0]) != MAGIC or int(h[16:18].view("<u2")[0]) != 0:
            break
        k = int(h[18:20].view("<u2")[0])
        if k == 0 or i + k > n:
            break
        t = mm[i + k - 1]
        if bytes(t[8:16]) != bytes(h[8:16]):
            break
        if games is not None:
            games.append((i, k, int(h[8:16].view("<u8")[0])))
        i += k
        good = i
    del mm
    return good


def shards(d: Path) -> list[Path]:
    """The shards of one replay dir: each `.wsr`, or its `.wsz` once
    compressed (both exist only for a moment while compressing)."""
    d = Path(d)
    z = {p.stem: p for p in d.glob("*.wsz")}
    return list(z.values()) + [p for p in d.glob("*.wsr") if p.stem not in z]


def count_records(d: Path) -> int:
    """Complete records in every shard of one replay dir."""
    s = load_schema(d)
    return sum(complete_records(p, s["record_size"]) for p in shards(d))


def _open(p: Path, rs: int, games: list) -> tuple[int, Path]:
    """complete_records() on p; if p is a .wsr compressed away meanwhile, its .wsz."""
    try:
        return complete_records(p, rs, games), p
    except FileNotFoundError:
        z = p.with_suffix(".wsz")
        games.clear()
        return complete_records(z, rs, games), z


def _mtime(p: Path) -> float:
    try:
        return p.stat().st_mtime
    except FileNotFoundError:  # a .wsr compressed away meanwhile (same mtime)
        return p.with_suffix(".wsz").stat().st_mtime


class Window:
    """The newest `max_records` records across `dirs` (newest dir first).

    max_games > 0 (train.py --window-games) caps by games instead: the newest
    `max_games` complete games, cutting the oldest shard taken at a game
    boundary. With max_games == 0 the selection is exactly the record cap
    (whole shards, newest first, until the cap is reached).

    `self.games` is an int64 array [n_games, 2] of (first global row, records
    in game) over the window, `self.game_uid` the games' uids."""

    def __init__(self, dirs: list[Path], max_records: int, holdout_mod: int = 20, max_games: int = 0):
        dirs = [Path(d) for d in dirs]
        self.schema = load_schema(dirs[0])
        for d in dirs[1:]:
            if load_schema(d) != self.schema:
                raise SystemExit(f"{d}: schema differs from {dirs[0]} (encoder or layout changed)")
        s = self.schema
        self.rs = s["record_size"]
        enc = s["encoder"]
        self.d = enc["d_dense"]
        self.cap = enc["card_cap"]
        self.pad = enc["card_pad"]
        self.n_card_rows = enc["n_card_rows"]
        self.pol_cap = s["pol_cap"]
        self.io_pool: ThreadPoolExecutor | None = None
        self.io_threads = 1
        self.maps: list = []  # np.memmap or WszShard
        games: list[tuple[int, int, int]] = []
        total = 0
        n_games = 0
        for d in dirs:
            for p in sorted(shards(d), key=_mtime, reverse=True):
                if max_games > 0:
                    if n_games >= max_games:
                        break
                elif total >= max_records:
                    break
                g: list = []
                n, p = _open(p, self.rs, g)
                if n == 0:
                    continue
                start = 0
                if max_games > 0 and n_games + len(g) > max_games:
                    # Keep only the newest games of this shard (appended last).
                    g = g[len(g) - (max_games - n_games):]
                    start = g[0][0]
                if p.suffix == ".wsz":
                    mm = WszShard(p, start)
                else:
                    try:
                        mm = np.memmap(p, dtype=np.uint8, mode="r", offset=start * self.rs, shape=(n - start, self.rs))
                    except FileNotFoundError:
                        mm = WszShard(p.with_suffix(".wsz"), start)
                self.maps.append(mm)
                games.extend((total + i - start, k, uid) for i, k, uid in g)
                total += n - start
                n_games += len(g)
        if not self.maps:
            raise SystemExit(f"no records in {', '.join(map(str, dirs))}")
        self.sizes = np.array([m.shape[0] for m in self.maps], dtype=np.int64)
        self.offsets = np.concatenate([[0], np.cumsum(self.sizes)])
        self.n = int(self.offsets[-1])
        # Hold out whole games (by uid) for validation.
        self.holdout_mod = holdout_mod
        self.games = np.array([(a, k) for a, k, _ in games], dtype=np.int64).reshape(-1, 2)
        self.game_uid = np.array([u for _, _, u in games], dtype=np.uint64)

    def game_rows(self, sel: np.ndarray) -> np.ndarray:
        """Global row indices of every record of the games self.games[sel]."""
        g = self.games[sel]
        if len(g) == 0:
            return np.zeros(0, dtype=np.int64)
        return np.concatenate([np.arange(a, a + k) for a, k in g])

    def pick_games(self, n: int, holdout: bool | None = True) -> np.ndarray:
        """Indices into self.games of `n` games chosen deterministically (by a
        hash of the uid), among held-out games (holdout=True), training games
        (False) or all (None)."""
        uid = self.game_uid
        ok = np.ones(len(uid), dtype=bool)
        if holdout is not None:
            ok = ((uid % np.uint64(self.holdout_mod)) == 0) == holdout
        cand = np.nonzero(ok)[0]
        order = np.argsort(splitmix64(uid[cand]), kind="stable")
        return np.sort(cand[order[:n]] if n > 0 else cand)

    def set_io_threads(self, n: int) -> None:
        """n > 1: rows() reads with n threads (train.py --prefetch N). The
        reads are page faults on the memory maps, mostly waiting on the disk,
        so they overlap well; the result is the same array."""
        self.io_threads = max(1, int(n))
        self.io_pool = ThreadPoolExecutor(self.io_threads, thread_name_prefix="rows") if self.io_threads > 1 else None

    def rows(self, idx: np.ndarray) -> np.ndarray:
        if self.io_pool is not None and len(idx) >= 4 * self.io_threads:
            return self._rows_parallel(idx)
        idx = np.sort(idx)
        out = np.empty((len(idx), self.rs), dtype=np.uint8)
        which = np.searchsorted(self.offsets, idx, side="right") - 1
        pos = 0
        for m in np.unique(which):
            sel = idx[which == m] - self.offsets[m]
            out[pos:pos + len(sel)] = self.maps[m][sel]
            pos += len(sel)
        return out

    def _rows_parallel(self, idx: np.ndarray) -> np.ndarray:
        """rows(idx) with the sorted indices split into io_threads contiguous
        slices, each filled by one thread: the same output, row for row."""
        idx = np.sort(idx)
        out = np.empty((len(idx), self.rs), dtype=np.uint8)
        which = np.searchsorted(self.offsets, idx, side="right") - 1
        local = idx - self.offsets[which]

        def fill(lo: int, hi: int) -> None:
            for m in np.unique(which[lo:hi]):
                at = np.nonzero(which[lo:hi] == m)[0] + lo
                out[at] = self.maps[m][local[at]]
        bounds = np.linspace(0, len(idx), self.io_threads + 1).astype(np.int64)
        for f in [self.io_pool.submit(fill, int(bounds[k]), int(bounds[k + 1])) for k in range(self.io_threads)]:
            f.result()
        return out

    def is_holdout(self, rows: np.ndarray) -> np.ndarray:
        uid = rows[:, 8:16].copy().view("<u8")[:, 0]
        return (uid % np.uint64(self.holdout_mod)) == 0

    def sample(self, rng: np.random.Generator, batch: int, holdout: bool = False) -> dict:
        """A batch of training (or held-out) records, parsed."""
        return self.parse(self.sample_rows(rng, batch, holdout))

    def sample_rows(self, rng: np.random.Generator, batch: int, holdout: bool = False) -> np.ndarray:
        """Raw rows of a batch of training (or held-out) records."""
        got = []
        need = batch
        tries = 0
        while need > 0 and tries < 50:
            idx = rng.integers(0, self.n, size=int(need * 1.2) + 8)
            r = self.rows(idx)
            r = r[self.is_holdout(r) == holdout]
            got.append(r[:need])
            need -= len(got[-1])
            tries += 1
        return np.concatenate(got)[:batch]

    def parse(self, r: np.ndarray) -> dict:
        s = self.schema
        b = len(r)
        cards = r[:, s["off_cards"]:s["off_cards"] + 2 * self.cap].copy().view("<u2").astype(np.int64)
        cards[cards == self.pad] = self.n_card_rows
        pol_id = r[:, s["off_pol_id"]:s["off_pol_id"] + 2 * self.pol_cap].copy().view("<u2").astype(np.int64)
        pol_n = r[:, s["off_pol_n"]:s["off_pol_n"] + 2 * self.pol_cap].copy().view("<u2").astype(np.float32)
        n_pol = r[:, 24:26].copy().view("<u2")[:, 0].astype(np.int64)
        pol_mask = np.arange(self.pol_cap)[None, :] < n_pol[:, None]
        return {
            "dense": r[:, s["off_dense"]:s["off_dense"] + self.d],
            "cards": cards,
            "n_players": r[:, 20].astype(np.int64),
            "pol_id": pol_id,
            "pol_n": pol_n,
            "pol_mask": pol_mask,
            "win": r[:, 32:52].copy().view("<f4"),
            "score": r[:, 52:72].copy().view("<f4"),
            "root_value": r[:, 28:32].copy().view("<f4")[:, 0],
            "sims": r[:, 26:28].copy().view("<u2")[:, 0].astype(np.int64),
            "uid": r[:, 8:16].copy().view("<u8")[:, 0],
            "ply": r[:, 16:18].copy().view("<u2")[:, 0].astype(np.int64),
            "n_in_game": r[:, 18:20].copy().view("<u2")[:, 0].astype(np.int64),
            "batch": b,
        }


# ---------------------------------------------------------------- card overlap (IMPROVEMENT-PLAN.md "Leakage")

# Card-table layout (src/encode.rs N_CARD_ROWS = sections x ids): bird
# sections x N_CARD_IDS, then bonus sections x N_BONUS_IDS, then hummingbird
# sections x N_HUM. A card *identity* ignores the section (a bird in hand and
# the same bird on a mat are one card). If the schema's n_card_rows does not
# match this layout, identities fall back to raw card rows (and say so).
CARD_LAYOUT = ((29, 768), (14, 128), (20, 40))  # (sections, ids): bird, bonus, hummingbird


def card_identity_map(n_card_rows: int) -> tuple[np.ndarray, str]:
    """row -> card identity (int64), and which mapping was used."""
    if sum(s * k for s, k in CARD_LAYOUT) != n_card_rows:
        return np.arange(n_card_rows, dtype=np.int64), "row"
    out = []
    base = 0
    for s, k in CARD_LAYOUT:
        out.append(np.tile(np.arange(k, dtype=np.int64), s) + base)
        base += k
    return np.concatenate(out), "identity"


def game_card_sets(win: Window, sel: np.ndarray, ident: np.ndarray, chunk: int = 8192) -> list[np.ndarray]:
    """For each game win.games[sel]: the sorted distinct card identities over
    every card row of every one of its records (padding excluded)."""
    off = win.schema["off_cards"]
    out: list[np.ndarray] = []
    for gi in sel:
        a, k = (int(x) for x in win.games[gi])
        parts = [np.zeros(0, dtype=np.int64)]
        for i in range(a, a + k, chunk):
            r = win.rows(np.arange(i, min(i + chunk, a + k)))
            c = r[:, off:off + 2 * win.cap].copy().view("<u2").reshape(-1)
            c = c[c != win.pad]
            parts.append(np.unique(ident[c.astype(np.int64)]))
        out.append(np.unique(np.concatenate(parts)))
    return out


def low_overlap_games(train_dirs: list, test_dirs: list, quantile: float = 0.25, test_games: int = 0) -> dict:
    """The low-overlap test subset (IMPROVEMENT-PLAN.md §2 "Leakage").

    Training games: every complete game in `train_dirs` that is not held out
    (uid % 20 != 0: the games train.py can train on). For each card identity
    c, f(c) = the fraction of training games in whose records c appears at
    least once (any section, any record). A test game's overlap score is the
    mean of f(c) over the distinct card identities in its records. The subset
    is the test games whose score is <= the `quantile` quantile of all test
    games' scores (the lowest quartile at 0.25; ties at the cut included).
    Deterministic: no RNG. Returns {"uids": [...], "cut": ..., "scores": {uid: score}, ...}."""
    tr = Window([Path(d) for d in train_dirs], 1 << 62)
    ident, how = card_identity_map(tr.n_card_rows)
    n_ident = int(ident.max()) + 1
    tsel = tr.pick_games(0, holdout=False)
    cnt = np.zeros(n_ident, dtype=np.int64)
    for s in game_card_sets(tr, tsel, ident):
        cnt[s] += 1
    frac = cnt / max(1, len(tsel))
    te = Window([Path(d) for d in test_dirs], 1 << 62)
    if te.n_card_rows != tr.n_card_rows:
        raise SystemExit("low_overlap_games: test and training card tables differ")
    esel = te.pick_games(test_games, holdout=None)
    sets = game_card_sets(te, esel, ident)
    scores = np.array([frac[s].mean() if len(s) else 0.0 for s in sets])
    uids = te.game_uid[esel]
    cut = float(np.quantile(scores, quantile)) if len(scores) else float("nan")
    pick = scores <= cut
    return {"definition": "test game score = mean over its distinct card identities of the fraction of training "
                          "games (uid%20!=0) containing that identity; subset = games with score <= the quantile",
            "quantile": quantile, "cut": cut, "identity": how, "train_games": int(len(tsel)),
            "test_games": int(len(esel)), "subset_games": int(pick.sum()),
            "score_mean": float(scores.mean()) if len(scores) else None,
            "subset_score_mean": float(scores[pick].mean()) if pick.any() else None,
            "uids": [int(u) for u in uids[pick]],
            "scores": {str(int(u)): float(s) for u, s in zip(uids, scores)}}
