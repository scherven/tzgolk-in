#!/usr/bin/env python3
"""card2vec a2: per-ability encoder (research report's recommended shape).

Each ability (and the header: cost, types, P/T) is its own short sequence,
read by a shared token transformer; a small transformer over the ability
vectors plus a learned card token pools them into the card vector. A card is
then an unordered set of abilities, and a long card no longer gets cut.

Same objectives and data as card2vec.py (a1): masked tree tokens and whole
subtrees; mana value, colours, core types and P/T predicted from the abilities
alone (the pooling just leaves the header out, and abilities never see the
header). No human data.

Writes OUT/ckpt.pt each epoch and on SIGTERM/SIGINT; rerun to resume.
Outputs OUT/emb-trained.npz, OUT/emb-random.npz, OUT/neighbours.txt, OUT/log.jsonl.

usage: python3.12 mtg/tools/card2vec2.py OUT [--epochs 15]
"""
import argparse, json, math, os, signal, sys, time
from collections import Counter
from pathlib import Path

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

sys.path.insert(0, str(Path(__file__).parent))
import text_value as tv  # noqa: E402
import card2vec as c1  # noqa: E402

SEGLEN = 96   # p99 ability length is ~92 tokens
MAXSEG = 17   # header + 16 abilities


def card_segments(f):
    """[(is_header, [(token, value)])]: the header first (if any), then one per ability."""
    segs = []
    head = []
    for k in c1.HEADER:
        if f.get(k) is not None:
            head.append(("K:" + k, 0.0))
            c1.flatten(f[k], head)
    if head:
        segs.append((True, [("[CLS]", 0.0)] + head))
    for k in c1.BODY:
        v = f.get(k)
        if not v:
            continue
        for it in (v if isinstance(v, list) and k != "keywords" else [v]):
            part = [("[CLS]", 0.0), ("K:" + k, 0.0)]
            c1.flatten(it, part)
            segs.append((False, part))
    return [(h, s[:SEGLEN]) for h, s in segs[:MAXSEG]]


def ability_kinds(f):
    """Labels for scoring by ability type (a card can have several)."""
    out = set()
    t = tv.types(f)
    if t & {"Instant", "Sorcery"}:
        out.add("spell")
    if any(isinstance(a, dict) and a.get("kind") == "Activated" and not a.get("is_mana_ability")
           for a in f.get("abilities") or []):
        out.add("activated")
    if f.get("triggers"):
        out.add("triggered")
    if f.get("static_abilities"):
        out.add("static")
    if f.get("replacements"):
        out.add("replacement")
    if "Creature" in t and not (f.get("abilities") or f.get("triggers") or f.get("static_abilities")
                                or f.get("replacements")):
        out.add("vanilla/keywords")
    return out


class Enc2(nn.Module):
    def __init__(self, V, d=256, layers=4, heads=4, pool_layers=2):
        super().__init__()
        self.d = d
        self.tok = nn.Embedding(V, d)
        self.val = nn.Linear(1, d)
        self.pos = nn.Embedding(SEGLEN, d)
        lay = nn.TransformerEncoderLayer(d, heads, 4 * d, dropout=0.1, batch_first=True, norm_first=True)
        self.tf = nn.TransformerEncoder(lay, layers, enable_nested_tensor=False)
        self.norm = nn.LayerNorm(d)
        self.card = nn.Parameter(torch.randn(d) * 0.02)
        self.kind = nn.Embedding(2, d)  # header / ability
        play = nn.TransformerEncoderLayer(d, heads, 4 * d, dropout=0.1, batch_first=True, norm_first=True)
        self.pool = nn.TransformerEncoder(play, pool_layers, enable_nested_tensor=False)
        self.pnorm = nn.LayerNorm(d)
        self.mlm = nn.Linear(d, V)
        self.mv = nn.Linear(d, 11)
        self.col = nn.Linear(d, len(c1.COLORS))
        self.typ = nn.Linear(d, len(c1.CORE))
        self.pw = nn.Linear(d, 11)
        self.tg = nn.Linear(d, 11)

    def tokens(self, ids, val):
        pos = torch.arange(ids.shape[1], device=ids.device)[None]
        h = self.tok(ids) + self.val(val[..., None]) + self.pos(pos)
        return self.norm(self.tf(h, src_key_padding_mask=ids == 0))

    def cards(self, h, gather, smask, is_head, drop_header=False):
        """h: token outputs (N, L, d); gather (B, S) segment index; smask (B, S) True = absent.
        Returns (card token output (B, d), card vector (B, 2d))."""
        seg = h[:, 0]  # each segment's [CLS]
        x = seg[gather] + self.kind(is_head.long())
        m = smask | (is_head & drop_header)
        B = x.shape[0]
        x = torch.cat([self.card.expand(B, 1, self.d), x], 1)
        m = torch.cat([torch.zeros(B, 1, dtype=torch.bool, device=x.device), m], 1)
        o = self.pnorm(self.pool(x, src_key_padding_mask=m))
        keep = (~m[:, 1:]).float()[..., None]
        mean = (o[:, 1:] * keep).sum(1) / keep.sum(1).clamp(min=1)
        return o[:, 0], torch.cat([o[:, 0], mean], -1)


def encode_all(keys, db, vocab):
    unk = vocab["[UNK]"]
    out = []
    for k in keys:
        segs = card_segments(db[k])
        out.append([(h, np.array([vocab.get(t, unk) for t, _ in s], np.int64), np.array([v for _, v in s], np.float32))
                    for h, s in segs])
    return out


def make_batch(cards, dev):
    """cards: list of [(is_head, ids, vals)] -> tensors with few distinct shapes (MPS caches per shape)."""
    segs = [s for c in cards for s in c]
    N = max(64, -(-len(segs) // 64) * 64)
    L = -(-max(len(s[1]) for s in segs) // 32) * 32 if segs else 32
    ids = np.zeros((N, L), np.int64); val = np.zeros((N, L), np.float32)
    ids[:, 0] = 1  # padding segments are a lone [CLS] (a fully masked row would give NaN)
    for i, (_, a, b) in enumerate(segs):
        ids[i, :len(a)] = a; val[i, :len(b)] = b
    S = max(1, max(len(c) for c in cards))
    gather = np.full((len(cards), S), N - 1, np.int64)  # N-1 is padding when unused; masked anyway
    smask = np.ones((len(cards), S), bool); head = np.zeros((len(cards), S), bool)
    j = 0
    for b, c in enumerate(cards):
        for s, (h, _, _) in enumerate(c):
            gather[b, s] = j; smask[b, s] = False; head[b, s] = h; j += 1
    t = lambda x: torch.from_numpy(x).to(dev)  # noqa: E731
    return t(ids), t(val), t(gather), t(smask), t(head)


@torch.no_grad()
def embed(model, data, dev, bs=128):
    model.eval()
    X = None
    for k in range(0, len(data), bs):
        ids, val, g, sm, hd = make_batch(data[k:k + bs], dev)
        _, v = model.cards(model.tokens(ids, val), g, sm, hd)
        v = v.float().cpu().numpy()
        if X is None:
            X = np.zeros((len(data), v.shape[1]), np.float32)
        X[k:k + bs] = v
        if dev.type == "mps":
            torch.mps.empty_cache()
    return X


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("--epochs", type=int, default=15)
    ap.add_argument("--bs", type=int, default=64)
    ap.add_argument("--lr", type=float, default=5e-4)
    ap.add_argument("--device", default="mps" if torch.backends.mps.is_available() else "cpu")
    ap.add_argument("--gpu-frac", type=float, default=0.4)
    ap.add_argument("--limit", type=int)
    a = ap.parse_args()
    try:
        os.nice(15)
    except OSError:
        pass
    torch.set_num_threads(1)
    np.seterr(all="ignore")
    out = Path(a.out); out.mkdir(parents=True, exist_ok=True)
    dev = torch.device(a.device)
    if dev.type == "mps":
        torch.mps.set_per_process_memory_fraction(a.gpu_frac)

    db = tv.db()
    keys = sorted(db)[:a.limit] if a.limit else sorted(db)
    cnt = Counter(t for k in keys for _, s in card_segments(db[k]) for t, _ in s)
    vocab = {t: i for i, t in enumerate(c1.SPECIAL)}
    for t, c in sorted(cnt.items()):
        if c >= 3 and t not in vocab:
            vocab[t] = len(vocab)
    (out / "vocab.json").write_text(json.dumps(vocab))
    data = encode_all(keys, db, vocab)
    T = [c1.targets(db[k]) for k in keys]
    nseg = np.array([len(c) for c in data])
    print(f"{len(keys)} cards, vocab {len(vocab)}, segments/card mean {nseg.mean():.2f} max {nseg.max()}", flush=True)

    torch.manual_seed(0)
    model = Enc2(len(vocab)).to(dev)
    if not (out / "emb-random.npz").exists():
        np.savez_compressed(out / "emb-random.npz", keys=np.array(keys), X=embed(model, data, dev).astype(np.float16))
    opt = torch.optim.AdamW(model.parameters(), lr=a.lr, weight_decay=0.01)
    total = math.ceil(len(keys) / a.bs) * a.epochs
    sched = torch.optim.lr_scheduler.LambdaLR(
        opt, lambda s: min(1, (s + 1) / 300) * 0.5 * (1 + math.cos(math.pi * min(s, total) / total)))
    ep0 = 0
    if (out / "ckpt.pt").exists():
        ck = torch.load(out / "ckpt.pt", map_location=dev)
        model.load_state_dict(ck["model"]); opt.load_state_dict(ck["opt"]); sched.load_state_dict(ck["sched"])
        ep0 = ck["epoch"]
        print(f"resumed after epoch {ep0}", flush=True)
    stop = {"flag": False}
    signal.signal(signal.SIGTERM, lambda *_: stop.update(flag=True))
    signal.signal(signal.SIGINT, lambda *_: stop.update(flag=True))

    def save(ep):
        torch.save({"model": model.state_dict(), "opt": opt.state_dict(), "sched": sched.state_dict(), "epoch": ep,
                    "vocab": len(vocab)}, out / "ckpt.tmp")
        os.replace(out / "ckpt.tmp", out / "ckpt.pt")

    rng = np.random.default_rng(ep0)
    for ep in range(ep0, a.epochs):
        model.train()
        perm = rng.permutation(len(keys)); G = a.bs * 50
        chunks = [sorted(perm[g:g + G], key=lambda i: sum(len(s[1]) for s in data[i])) for g in range(0, len(perm), G)]
        batches = [ch[k:k + a.bs] for ch in chunks for k in range(0, len(ch), a.bs)]
        agg = Counter(); n = 0; te = time.time()
        for bi in rng.permutation(len(batches)):
            idx = batches[bi]
            ids, val, g, sm, hd = make_batch([data[i] for i in idx], dev)
            mids, mval, tgt = c1.mask_batch(ids, val, vocab, rng)
            h = model.tokens(mids, mval)
            sel = tgt != -100
            l_mlm = F.cross_entropy(model.mlm(h[sel]), tgt[sel])
            c, _ = model.cards(h, g, sm, hd, drop_header=True)
            mv = torch.tensor([T[i][0] for i in idx], device=dev)
            col = torch.tensor([T[i][1] for i in idx], device=dev)
            typ = torch.tensor([T[i][2] for i in idx], device=dev)
            pw = torch.tensor([T[i][3] for i in idx], device=dev)
            tg = torch.tensor([T[i][4] for i in idx], device=dev)
            l_mv = F.cross_entropy(model.mv(c), mv)
            l_col = F.binary_cross_entropy_with_logits(model.col(c), col)
            l_typ = F.binary_cross_entropy_with_logits(model.typ(c), typ)
            l_pt = (F.cross_entropy(model.pw(c), pw, ignore_index=-100) if (pw >= 0).any() else 0) + \
                   (F.cross_entropy(model.tg(c), tg, ignore_index=-100) if (tg >= 0).any() else 0)
            loss = l_mlm + 0.5 * (l_mv + l_col + l_typ + 0.5 * l_pt)
            opt.zero_grad(set_to_none=True)
            loss.backward()
            torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
            opt.step(); sched.step()
            if dev.type == "mps":
                torch.mps.empty_cache()
            with torch.no_grad():
                agg["mlm"] += float(l_mlm); agg["mv"] += float(l_mv); agg["col"] += float(l_col)
                agg["typ"] += float(l_typ); agg["pt"] += float(l_pt)
                agg["mv_acc"] += float((model.mv(c).argmax(-1) == mv).float().mean())
            n += 1
            if stop["flag"]:
                save(ep)
                print("stopped; checkpoint saved", flush=True)
                sys.exit(130)
        row = {"epoch": ep + 1, **{k: round(v / n, 4) for k, v in agg.items()}, "sec": round(time.time() - te),
               "time": time.strftime("%Y-%m-%d %H:%M:%S")}
        print(json.dumps(row), flush=True)
        with open(out / "log.jsonl", "a") as fh:
            fh.write(json.dumps(row) + "\n")
        save(ep + 1)

    X = embed(model, data, dev)
    np.savez_compressed(out / "emb-trained.npz", keys=np.array(keys), X=X.astype(np.float16))
    R = np.load(out / "emb-random.npz")["X"].astype(np.float32)
    txt = ["== trained =="] + c1.neighbours(X, keys, c1.PROBES) + ["", "== untrained =="] + c1.neighbours(R, keys, c1.PROBES)
    (out / "neighbours.txt").write_text("\n".join(txt) + "\n")
    print("\n".join(txt[:len(c1.PROBES) + 1]), flush=True)


if __name__ == "__main__":
    main()
