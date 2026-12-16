"""Compressed replay shards: `*.wsz`, zstd in blocks of a few records.

A `.wsr` shard (src/record.rs) is fixed-size records, mostly padding; zstd
shrinks it ~40x. To keep random access for training, records are compressed
in independent blocks of `block` records, with an index at the end:

    [block 0][block 1]...[block n-1]
    [u64 block offsets, n+1 of them]
    [i64 games, n_games x 3: first record, records in game, uid (as i64)]
    [trailer, 64 bytes: b"WSZ1", u32 record_size, u32 block, u32 n_blocks,
     u64 n_records, u64 offsets_pos, u64 n_games, u64 games_pos, 16 bytes 0]

Only complete games are kept (as `replay.complete_records` would read them).
Compressing a shard writes `name.wsz.tmp`, checks it decodes to the same
bytes, renames it to `name.wsz` with the source's mtime (Window orders shards
by mtime), then removes `name.wsr`.

zstd comes from libzstd through ctypes (Homebrew's, or the system's), or the
`zstandard` module if that is installed: nothing to pip install here.

    python train/wsz.py REPLAY_DIR...    compress every .wsr in these dirs

Only compress a dir that nothing writes any more: self-play appends to the
newest one, and parity.py / netcheck read `.wsr` from the one just trained on.
"""

from __future__ import annotations

import ctypes
import ctypes.util
import os
import struct
import sys
import threading
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

MAGIC = b"WSZ1"
TRAILER = struct.Struct("<4sIIIQQQQ16x")
assert TRAILER.size == 64
BLOCK = 16
LEVEL = 9


class _Zstd:
    """Block compress / decompress with libzstd (ctypes; releases the GIL)."""

    def __init__(self) -> None:
        self.lib = None
        self.mod = None
        names = [os.environ.get("WSZ_LIBZSTD"), "/opt/homebrew/lib/libzstd.dylib",
                 "/usr/local/lib/libzstd.dylib", ctypes.util.find_library("zstd")]
        for n in names:
            if not n:
                continue
            try:
                lib = ctypes.CDLL(n)
            except OSError:
                continue
            sz, vp = ctypes.c_size_t, ctypes.c_void_p
            lib.ZSTD_compress.restype = sz
            lib.ZSTD_compress.argtypes = [vp, sz, vp, sz, ctypes.c_int]
            lib.ZSTD_decompress.restype = sz
            lib.ZSTD_decompress.argtypes = [vp, sz, vp, sz]
            lib.ZSTD_compressBound.restype = sz
            lib.ZSTD_compressBound.argtypes = [sz]
            lib.ZSTD_isError.restype = ctypes.c_uint
            lib.ZSTD_isError.argtypes = [sz]
            lib.ZSTD_createDCtx.restype = vp
            lib.ZSTD_decompressDCtx.restype = sz
            lib.ZSTD_decompressDCtx.argtypes = [vp, vp, sz, vp, sz]
            self.lib = lib
            self.local = threading.local()
            return
        try:
            import zstandard  # type: ignore
            self.mod = zstandard
        except ImportError:
            raise SystemExit("wsz: no libzstd (brew install zstd) and no zstandard module")

    def compress(self, src: np.ndarray, level: int) -> bytes:
        src = np.ascontiguousarray(src)
        if self.mod is not None:
            return self.mod.ZstdCompressor(level=level).compress(src.tobytes())
        cap = self.lib.ZSTD_compressBound(src.nbytes)
        dst = ctypes.create_string_buffer(cap)
        n = self.lib.ZSTD_compress(dst, cap, src.ctypes.data, src.nbytes, level)
        if self.lib.ZSTD_isError(n):
            raise RuntimeError("ZSTD_compress failed")
        return dst.raw[:n]

    def decompress_into(self, src: np.ndarray, dst: np.ndarray) -> None:
        """Decompress `src` (a uint8 view) into the contiguous uint8 `dst`."""
        if self.mod is not None:
            b = self.mod.ZstdDecompressor().decompress(src.tobytes(), max_output_size=dst.nbytes)
            dst[:] = np.frombuffer(b, dtype=np.uint8)
            return
        ctx = getattr(self.local, "dctx", None)
        if ctx is None:  # one decompression context per thread, reused
            ctx = self.local.dctx = self.lib.ZSTD_createDCtx()
        n = self.lib.ZSTD_decompressDCtx(ctx, dst.ctypes.data, dst.nbytes, src.ctypes.data, src.nbytes)
        if self.lib.ZSTD_isError(n) or n != dst.nbytes:
            raise RuntimeError("ZSTD_decompress failed (corrupt .wsz block?)")


_Z: _Zstd | None = None


def zstd() -> _Zstd:
    global _Z
    if _Z is None:
        _Z = _Zstd()
    return _Z


class WszShard:
    """Read-only view of one `.wsz` shard: `shape`, `games` and fancy row
    indexing (`shard[idx]` -> uint8 [len(idx), record_size]), like the
    np.memmap of a `.wsr` that replay.Window indexes. `start` drops the
    first records (Window's game cap keeps a shard's newest games)."""

    def __init__(self, path: Path, start: int = 0) -> None:
        self.path = Path(path)
        self.mm = np.memmap(self.path, dtype=np.uint8, mode="r")
        magic, rs, block, nb, n, off_pos, n_games, games_pos = TRAILER.unpack(bytes(self.mm[-TRAILER.size:]))
        if magic != MAGIC:
            raise ValueError(f"{path}: not a .wsz shard")
        self.rs, self.block, self.n_blocks, self.n_records = rs, block, nb, n
        self.offs = np.frombuffer(self.mm, dtype="<u8", count=nb + 1, offset=off_pos).astype(np.int64)
        g = np.frombuffer(self.mm, dtype="<i8", count=3 * n_games, offset=games_pos).reshape(-1, 3)
        self.game_list = [(int(a), int(k), int(np.int64(u).view(np.uint64))) for a, k, u in g]
        self.start = start
        self.shape = (n - start, rs)

    def block_rows(self, b: int) -> np.ndarray:
        lo = b * self.block
        k = min(self.block, self.n_records - lo)
        out = np.empty((k, self.rs), dtype=np.uint8)
        zstd().decompress_into(self.mm[self.offs[b]:self.offs[b + 1]], out.reshape(-1))
        return out

    def __getitem__(self, idx) -> np.ndarray:
        idx = np.asarray(idx, dtype=np.int64).reshape(-1) + self.start
        blk = idx // self.block
        ub, inv = np.unique(blk, return_inverse=True)
        buf = np.empty((len(ub), self.block, self.rs), dtype=np.uint8)
        z, offs, mm, nrec = zstd(), self.offs, self.mm, self.n_records
        for i, b in enumerate(ub.tolist()):
            k = min(self.block, nrec - b * self.block)
            z.decompress_into(mm[offs[b]:offs[b + 1]], buf[i, :k].reshape(-1))
        return buf[inv, idx - blk * self.block]


def wsz_games(path: Path, games: list | None = None) -> int:
    """complete_records() for a .wsz: every record in it is complete."""
    s = WszShard(path)
    if games is not None:
        games.extend(s.game_list)
    return s.n_records


def compress_shard(src: Path, rs: int, block: int = BLOCK, level: int = LEVEL, threads: int = 8) -> tuple[int, int]:
    """Compress one .wsr to .wsz (verified), then remove the .wsr.
    Returns (bytes before, bytes after)."""
    from replay import complete_records  # replay imports this module too
    src = Path(src)
    dst = src.with_suffix(".wsz")
    tmp = src.with_suffix(".wsz.tmp")
    games: list = []
    n = complete_records(src, rs, games)
    before = src.stat().st_size
    mtime = src.stat().st_mtime
    if n == 0:
        return before, before
    mm = np.memmap(src, dtype=np.uint8, mode="r", shape=(n, rs))
    nb = (n + block - 1) // block
    z = zstd()
    with ThreadPoolExecutor(threads) as ex:
        blobs = list(ex.map(lambda b: z.compress(mm[b * block:(b + 1) * block], level), range(nb)))
    offs = np.zeros(nb + 1, dtype="<u8")
    offs[1:] = np.cumsum([len(x) for x in blobs])
    g = np.array([(a, k, np.uint64(u).view(np.int64)) for a, k, u in games], dtype="<i8").reshape(-1, 3)
    with open(tmp, "wb") as f:
        for x in blobs:
            f.write(x)
        off_pos = f.tell()
        f.write(offs.tobytes())
        games_pos = f.tell()
        f.write(g.tobytes())
        f.write(TRAILER.pack(MAGIC, rs, block, nb, n, off_pos, len(g), games_pos))
        f.flush()
        os.fsync(f.fileno())
    # Verify: every block decodes to the source bytes, and the index matches.
    s = WszShard(tmp)
    if s.n_records != n or s.game_list != games:
        tmp.unlink()
        raise RuntimeError(f"{src}: .wsz index check failed")

    def same(b: int) -> bool:
        return np.array_equal(s.block_rows(b), mm[b * block:(b + 1) * block])
    with ThreadPoolExecutor(threads) as ex:
        ok = all(ex.map(same, range(nb)))
    del s
    if not ok:
        tmp.unlink()
        raise RuntimeError(f"{src}: .wsz does not decode to the source records")
    del mm
    os.utime(tmp, (mtime, mtime))
    os.replace(tmp, dst)
    src.unlink()
    return before, dst.stat().st_size


def compress_dir(d: Path, threads: int = 8) -> tuple[int, int]:
    import json
    d = Path(d)
    rs = json.loads((d / "schema.json").read_text())["record_size"]
    tot_a = tot_b = 0
    for p in sorted(d.glob("*.wsz.tmp")):
        p.unlink()  # an interrupted earlier compress; its .wsr is still there
    for p in sorted(d.glob("*.wsr")):
        if p.with_suffix(".wsz").exists():
            p.unlink()  # compressed and verified; only the removal was interrupted
            continue
        a, b = compress_shard(p, rs, threads=threads)
        tot_a += a
        tot_b += b
    return tot_a, tot_b


def main() -> None:
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    dirs = [Path(x) for x in sys.argv[1:]]
    if not dirs:
        raise SystemExit(__doc__)
    for d in dirs:
        if not (d / "schema.json").exists():
            print(f"wsz: {d}: no schema.json, skipped")
            continue
        a, b = compress_dir(d)
        if a:
            print(f"wsz: {d}: {a / 1e9:.2f} GB -> {b / 1e9:.3f} GB ({a / max(b, 1):.0f}x)", flush=True)


if __name__ == "__main__":
    main()
