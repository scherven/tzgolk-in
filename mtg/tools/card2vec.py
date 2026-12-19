#!/usr/bin/env python3
"""card2vec, first trial: a small transformer that reads a card's parsed
rules tree (phase's card-data.json) and is trained with no human data.

Objectives (research report "Card2vec encoder prior work", steps 1-3):
- masked tree: hide random tokens plus one whole bracketed subtree, predict them;
- attributes: from the rules alone (cost, types and P/T hidden), predict mana
  value, colours, core types, power and toughness.

The card vector is the [CLS] output concatenated with the mean of the token
outputs, read from the full card (header included). The same network with
untrained weights is saved too, as the baseline any learning has to beat.

Every card in card-data.json is used (its trees only; no names, no text,
no ratings), so the probe's test cards are seen here unlabelled. 17Lands
data is never read; text_fit17l --emb scores the vectors.

Writes OUT/ckpt.pt after each epoch and on SIGTERM/SIGINT; rerun to resume.
Outputs OUT/emb-trained.npz, OUT/emb-random.npz (keys = card-data keys),
OUT/neighbours.txt, OUT/log.jsonl.

usage: python3.12 mtg/tools/card2vec.py OUT [--epochs 30] [--device mps]
"""
import argparse, json, math, os, random, signal, sys, time
from collections import Counter
from pathlib import Path

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

sys.path.insert(0, str(Path(__file__).parent))
import text_value as tv  # noqa: E402

SKIP = tv.SKIP | {"rulings", "brawl_commander", "is_commander", "is_oathbreaker", "bracket_signals",
                  "parse_warnings", "face_index", "layout", "deck_copy_limit", "no_maximum_deck_size",
                  "pregame_color_choice"}
HEADER = ("mana_cost", "card_type", "power", "toughness", "loyalty", "defense")
BODY = ("keywords", "abilities", "triggers", "static_abilities", "replacements", "additional_cost", "modal",
        "casting_options", "casting_restrictions", "strive_cost", "solve_condition", "cleave_variant")
SPECIAL = ["[PAD]", "[CLS]", "[MASK]", "[UNK]", "(", ")"]
COLORS = ["White", "Blue", "Black", "Red", "Green"]
CORE = ["Creature", "Instant", "Sorcery", "Artifact", "Enchantment", "Land", "Planeswalker", "Battle", "Kindred"]
MAXLEN = 192  # p95 is ~150 tokens; longer cards are cut
MAXSEG = 16


# ------------------------------------------------------------ tokenizer

def num_tok(v):
    if v < 0:
        return "N:neg"
    return f"N:{int(v)}" if v <= 10 else "N:big"


def flatten(o, out):
    """Pre-order walk: type tags, key tokens, short strings, numbers; ( ) around
    nested structures. Nulls, falses and empty lists are dropped."""
    if isinstance(o, dict):
        if isinstance(o.get("type"), str):
            out.append(("T:" + o["type"], 0.0))
        for k, v in o.items():
            if k in SKIP or k == "type" or v is None or v is False or v == [] or v == {}:
                continue
            out.append(("K:" + k, 0.0))
            flatten(v, out)
    elif isinstance(o, list):
        out.append(("(", 0.0))
        for v in o:
            flatten(v, out)
        out.append((")", 0.0))
    elif isinstance(o, bool):
        pass  # the key token already says it is true
    elif isinstance(o, (int, float)):
        out.append((num_tok(o), math.copysign(math.log1p(abs(o)), o) / 3))
    elif isinstance(o, str):
        out.append(("S:" + o if len(o) < 40 else "S:<long>", 0.0))


def card_tokens(f, header=True):
    """[(token, value, segment)]: segment 0 = header, 1.. = one per ability."""
    seq = [("[CLS]", 0.0, 0)]
    if header:
        for k in HEADER:
            if f.get(k) is not None:
                part = [("K:" + k, 0.0)]
                flatten(f[k], part)
                seq += [(t, v, 0) for t, v in part]
    seg = 1
    for k in BODY:
        v = f.get(k)
        if not v:
            continue
        items = v if isinstance(v, list) and k != "keywords" else [v]
        for it in items:
            part = [("K:" + k, 0.0)]
            flatten(it, part)
            seq += [(t, x, min(seg, MAXSEG - 1)) for t, x in part]
            seg += 1
    return seq[:MAXLEN]


def targets(f):
    c = f.get("mana_cost") or {}
    shards = c.get("shards") or [] if c.get("type") == "Cost" else []
    mv = min(tv.mana_value(f), 10)
    cols = [float(any(col in str(s) for s in shards)) for col in COLORS]
    core = set((f.get("card_type") or {}).get("core_types") or [])
    typ = [float(t in core) for t in CORE]

    def pt(x):
        return min(int(x["value"]), 10) if isinstance(x, dict) and x.get("type") == "Fixed" \
            and isinstance(x.get("value"), (int, float)) and x["value"] >= 0 else -100
    return mv, cols, typ, pt(f.get("power")), pt(f.get("toughness"))


# ------------------------------------------------------------ model

class Enc(nn.Module):
    def __init__(self, V, d=256, layers=4, heads=4):
        super().__init__()
        self.tok = nn.Embedding(V, d)
        self.val = nn.Linear(1, d)
        self.pos = nn.Embedding(MAXLEN, d)
        self.seg = nn.Embedding(MAXSEG, d)
        layer = nn.TransformerEncoderLayer(d, heads, 4 * d, dropout=0.1, batch_first=True, norm_first=True)
        self.tf = nn.TransformerEncoder(layer, layers, enable_nested_tensor=False)
        self.norm = nn.LayerNorm(d)
        self.mlm = nn.Linear(d, V)
        self.mv = nn.Linear(d, 11)
        self.col = nn.Linear(d, len(COLORS))
        self.typ = nn.Linear(d, len(CORE))
        self.pw = nn.Linear(d, 11)
        self.tg = nn.Linear(d, 11)

    def forward(self, ids, val, seg):
        pad = ids == 0
        pos = torch.arange(ids.shape[1], device=ids.device)[None]
        h = self.tok(ids) + self.val(val[..., None]) + self.pos(pos) + self.seg(seg)
        h = self.norm(self.tf(h, src_key_padding_mask=pad))
        return h, pad

    def vector(self, h, pad):
        keep = (~pad).float()[..., None]
        return torch.cat([h[:, 0], (h * keep).sum(1) / keep.sum(1).clamp(min=1)], -1)


# ------------------------------------------------------------ data

def encode(seqs, vocab):
    unk = vocab["[UNK]"]
    return [(np.array([vocab.get(t, unk) for t, _, _ in s], np.int64), np.array([v for _, v, _ in s], np.float32),
             np.array([g for _, _, g in s], np.int64)) for s in seqs]


def batch(items, dev):
    L = -(-max(len(i[0]) for i in items) // 64) * 64  # few shapes: MPS compiles and caches per shape
    ids = np.zeros((len(items), L), np.int64); val = np.zeros((len(items), L), np.float32)
    seg = np.zeros((len(items), L), np.int64)
    for j, (a, b, c) in enumerate(items):
        ids[j, :len(a)] = a; val[j, :len(b)] = b; seg[j, :len(c)] = c
    return torch.from_numpy(ids).to(dev), torch.from_numpy(val).to(dev), torch.from_numpy(seg).to(dev)


def mask_batch(ids, val, vocab, rng, p=0.15):
    """Random tokens plus, for half the cards, one whole (...) subtree."""
    ids0 = ids.clone()
    special = ids < len(SPECIAL)
    special |= ids == vocab["("]  # brackets count as special for random picks; spans include them
    m = (torch.rand(ids.shape, device=ids.device) < p) & ~special
    opn, cls = vocab["("], vocab[")"]
    a = ids.cpu().numpy()
    span = np.zeros(a.shape, bool)
    for j in range(a.shape[0]):
        if rng.random() < 0.5:
            starts = np.nonzero(a[j] == opn)[0]
            if len(starts):
                s = rng.choice(starts); depth = 0
                for e in range(s, a.shape[1]):
                    depth += int(a[j, e] == opn) - int(a[j, e] == cls)
                    if depth == 0:
                        break
                if e - s <= 24:
                    span[j, s + 1:e] = True
    m |= torch.from_numpy(span).to(ids.device)
    m &= ids != 0
    tgt = torch.where(m, ids0, torch.full_like(ids0, -100))
    r = torch.rand(ids.shape, device=ids.device)
    ids = torch.where(m & (r < 0.8), torch.full_like(ids, vocab["[MASK]"]), ids)
    rnd = torch.randint(len(SPECIAL), len(vocab), ids.shape, device=ids.device)
    ids = torch.where(m & (r >= 0.8) & (r < 0.9), rnd, ids)
    val = torch.where(m, torch.zeros_like(val), val)
    return ids, val, tgt


@torch.no_grad()
def embed(model, data, dev, bs=256):
    model.eval()
    out = []
    order = sorted(range(len(data)), key=lambda i: len(data[i][0]))
    for k in range(0, len(order), bs):
        idx = order[k:k + bs]
        ids, val, seg = batch([data[i] for i in idx], dev)
        h, pad = model(ids, val, seg)
        out.append((idx, model.vector(h, pad).float().cpu().numpy()))
    X = np.zeros((len(data), out[0][1].shape[1]), np.float32)
    for idx, v in out:
        X[idx] = v
    return X


def neighbours(X, keys, probes, k=6):
    X = X.astype(np.float64); Z = X - X.mean(0); Z /= np.linalg.norm(Z, axis=1, keepdims=True) + 1e-8
    ki = {c: i for i, c in enumerate(keys)}
    lines = []
    for p in probes:
        if p not in ki:
            continue
        s = Z @ Z[ki[p]]
        o = [i for i in np.argsort(-s) if keys[i] != p][:k]
        lines.append(f"{p}: " + ", ".join(f"{keys[i]} ({s[i]:.2f})" for i in o))
    return lines


PROBES = ["shock", "lightning bolt", "llanowar elves", "pacifism", "divination", "grizzly bears", "serra angel",
          "murder", "giant growth", "counterspell", "wrath of god", "doom blade", "ajani's pridemate",
          "goblin guide", "sol ring", "evolving wilds", "thragtusk", "baneslayer angel"]


# ------------------------------------------------------------ main

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("--epochs", type=int, default=30)
    ap.add_argument("--bs", type=int, default=64)
    ap.add_argument("--lr", type=float, default=5e-4)
    ap.add_argument("--d", type=int, default=256)
    ap.add_argument("--layers", type=int, default=4)
    ap.add_argument("--device", default="mps" if torch.backends.mps.is_available() else "cpu")
    ap.add_argument("--gpu-frac", type=float, default=0.4, help="MPS memory cap, fraction of the GPU's limit")
    ap.add_argument("--debug-mem", action="store_true")
    ap.add_argument("--limit", type=int, help="first N cards only (smoke test)")
    a = ap.parse_args()
    try:
        os.nice(15)
    except OSError:
        pass
    torch.set_num_threads(1)
    np.seterr(all="ignore")  # spurious matmul warnings from macOS Accelerate
    out = Path(a.out); out.mkdir(parents=True, exist_ok=True)
    dev = torch.device(a.device)
    if dev.type == "mps":
        # hard cap on GPU memory (unified with system RAM): the first run grew to 16 GB and swapped the Mac
        torch.mps.set_per_process_memory_fraction(a.gpu_frac)

    db = tv.db()
    keys = sorted(db)[:a.limit] if a.limit else sorted(db)
    t0 = time.time()
    full = [card_tokens(db[k]) for k in keys]
    body = [card_tokens(db[k], header=False) for k in keys]
    cnt = Counter(t for s in full for t, _, _ in s)
    vocab = {t: i for i, t in enumerate(SPECIAL)}
    for t, c in sorted(cnt.items()):
        if c >= 3 and t not in vocab:
            vocab[t] = len(vocab)
    lens = np.array([len(s) for s in full])
    print(f"{len(keys)} cards, vocab {len(vocab)}, tokens/card median {np.median(lens):.0f} p95 "
          f"{np.percentile(lens, 95):.0f} max {lens.max()} (cap {MAXLEN}); {time.time() - t0:.0f}s", flush=True)
    (out / "vocab.json").write_text(json.dumps(vocab))
    D_full, D_body = encode(full, vocab), encode(body, vocab)
    T = [targets(db[k]) for k in keys]

    torch.manual_seed(0)
    model = Enc(len(vocab), a.d, a.layers).to(dev)
    if not (out / "emb-random.npz").exists():
        np.savez_compressed(out / "emb-random.npz", keys=np.array(keys), X=embed(model, D_full, dev).astype(np.float16))
    opt = torch.optim.AdamW(model.parameters(), lr=a.lr, weight_decay=0.01)
    steps_per = math.ceil(len(keys) / a.bs); total = steps_per * a.epochs
    sched = torch.optim.lr_scheduler.LambdaLR(
        opt, lambda s: min(1, (s + 1) / 300) * 0.5 * (1 + math.cos(math.pi * min(s, total) / total)))
    ep0 = 0
    if (out / "ckpt.pt").exists():
        ck = torch.load(out / "ckpt.pt", map_location=dev)
        model.load_state_dict(ck["model"]); opt.load_state_dict(ck["opt"]); sched.load_state_dict(ck["sched"])
        ep0 = ck["epoch"]
        print(f"resumed after epoch {ep0}", flush=True)

    stop = {"flag": False}

    def on_sig(*_):
        stop["flag"] = True
    signal.signal(signal.SIGTERM, on_sig); signal.signal(signal.SIGINT, on_sig)

    def save(ep):
        tmp = out / "ckpt.tmp"
        torch.save({"model": model.state_dict(), "opt": opt.state_dict(), "sched": sched.state_dict(), "epoch": ep}, tmp)
        os.replace(tmp, out / "ckpt.pt")

    rng = np.random.default_rng(ep0)
    for ep in range(ep0, a.epochs):
        model.train()
        # batches of similar length (shorter padding), in random order
        perm = rng.permutation(len(keys)); G = a.bs * 50
        chunks = [sorted(perm[g:g + G], key=lambda i: len(D_full[i][0])) for g in range(0, len(perm), G)]
        batches = [ch[k:k + a.bs] for ch in chunks for k in range(0, len(ch), a.bs)]
        agg = Counter(); n = 0; te = time.time()
        for bi in rng.permutation(len(batches)):
            idx = batches[bi]
            ids, val, seg = batch([D_full[i] for i in idx], dev)
            mids, mval, tgt = mask_batch(ids, val, vocab, rng)
            h, pad = model(mids, mval, seg)
            sel = tgt != -100  # vocabulary logits only where something was hidden
            l_mlm = F.cross_entropy(model.mlm(h[sel]), tgt[sel])
            bids, bval, bseg = batch([D_body[i] for i in idx], dev)
            hb, _ = model(bids, bval, bseg)
            c = hb[:, 0]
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
                torch.mps.empty_cache()  # the MPS cache grows ~1 GB per batch shape otherwise
            with torch.no_grad():
                agg["mlm"] += float(l_mlm); agg["mv"] += float(l_mv); agg["col"] += float(l_col)
                agg["typ"] += float(l_typ); agg["pt"] += float(l_pt)
                agg["mv_acc"] += float((model.mv(c).argmax(-1) == mv).float().mean())
            n += 1
            if a.debug_mem and dev.type == "mps" and n % 10 == 0:
                print(n, ids.shape, int(sel.sum()), round(torch.mps.current_allocated_memory() / 2**20),
                      round(torch.mps.driver_allocated_memory() / 2**20), flush=True)
            if stop["flag"]:
                break
        if stop["flag"]:
            save(ep)  # the interrupted epoch is redone on resume
            print("stopped; checkpoint saved", flush=True)
            sys.exit(130)
        row = {"epoch": ep + 1, **{k: round(v / n, 4) for k, v in agg.items()}, "sec": round(time.time() - te),
               "lr": sched.get_last_lr()[0], "time": time.strftime("%Y-%m-%d %H:%M:%S")}
        print(json.dumps(row), flush=True)
        with open(out / "log.jsonl", "a") as fh:
            fh.write(json.dumps(row) + "\n")
        save(ep + 1)
        if dev.type == "mps":
            torch.mps.empty_cache()

    X = embed(model, D_full, dev)
    np.savez_compressed(out / "emb-trained.npz", keys=np.array(keys), X=X.astype(np.float16))
    R = np.load(out / "emb-random.npz")["X"].astype(np.float32)
    txt = ["== trained =="] + neighbours(X, keys, PROBES) + ["", "== untrained =="] + neighbours(R, keys, PROBES)
    (out / "neighbours.txt").write_text("\n".join(txt) + "\n")
    print("\n".join(txt[:len(PROBES) + 1]), flush=True)


if __name__ == "__main__":
    main()
