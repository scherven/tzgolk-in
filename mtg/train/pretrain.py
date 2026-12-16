#!/usr/bin/env python3
"""Supervised pretraining of a layer's policy on human decisions (behaviour
cloning), from shards written by `mtg-17l` (mtg/ai/src/human.rs).

  python3 mtg/train/pretrain.py --data mtg/data.nosync/human/fdn-premier \
      --run mtg/data.nosync/pretrain/fdn-pick [--epochs 2] [--min-skill 0]

DATA holds spec.json, entities.f32 (the card table, when the spec has an
"entity" section), train/sNNN and test/sNNN. The net is selfplay's
`model.Net` with the same architecture flags as ppo.py, so RUN/state.pt is a
valid `ppo.py --init` and RUN/net.safetensors a room agent (`net:`).

Loss: cross-entropy of the human's pick over the legal ids (the id head plus
the action-feature head), optionally weighted toward stronger drafters
(--skill-weight: weight = 1 + w * max(0, skill - 0.5) * 10, from the 17Lands
win-rate bucket). Only the policy is trained; value heads stay as they are
(they learn in RL, where the score is the deck model's).

Evaluation on the held-out drafts (test/): top-1 agreement with the human
pick and mean NLL, overall, by pack, by pick bucket, and for drafters with a
win-rate bucket ≥ 0.58 ("top"). Written to RUN/eval.jsonl after each epoch.

Recoverable: RUN/state.pt (model, optimizer, epoch, shard position) is
written after every shard; rerunning the same command resumes. Ctrl-C /
SIGTERM finish the current minibatch, save and exit 0.
"""
from __future__ import annotations

import argparse
import json
import os
import signal
import sys
import time
from pathlib import Path

import numpy as np
import torch
import torch.nn.functional as F

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "selfplay" / "train"))
from model import Net, export  # noqa: E402
from shards import Ragged, load_shard  # noqa: E402

STOP = False


def on_signal(*_):
    global STOP
    STOP = True
    print("stopping after this minibatch…", flush=True)


def load(d: Path, spec: dict) -> dict:
    b = load_shard(d, spec)
    for k in ("skill", "rank", "wins"):
        f = d / f"{k}.u8"
        b[k] = np.fromfile(f, dtype=np.uint8) if f.exists() else np.zeros(len(b["act"]), np.uint8)
    b["legal_r"] = Ragged(b["legal"].astype(np.int64), b["nlegal"])
    b["afeat_r"] = Ragged(b["afeat"], b["nlegal"]) if "afeat" in b else None
    b["sp_r"] = Ragged(b["sp"], b["nsp"]) if "sp" in b else None
    return b


def logits(model: Net, b: dict, rows: np.ndarray, dev):
    sl = torch.from_numpy(rows).to(dev)
    ids_f, row, col, L = b["legal_r"].take(rows)
    ids = np.zeros((len(rows), L), dtype=np.int64)
    ids[row, col] = ids_f
    mask = np.zeros((len(rows), L), dtype=bool)
    mask[row, col] = True
    sp = None
    if b["sp_r"] is not None:
        v, rr, _, _ = b["sp_r"].take(rows)
        sp = (torch.from_numpy(v).to(dev), torch.from_numpy(rr).to(dev))
    obs = torch.from_numpy(b["obs"][rows]).to(dev)
    z = model.trunk(obs, sp)
    a = None
    if b["afeat_r"] is not None:
        f, _, _, _ = b["afeat_r"].take(rows)
        a = (torch.from_numpy(f).to(dev), torch.from_numpy(row).to(dev), torch.from_numpy(col).to(dev))
    del sl
    lg = model.policy_logits(z, torch.from_numpy(ids).to(dev), torch.from_numpy(mask).to(dev), a)
    return F.log_softmax(lg, dim=1)


def evaluate(model: Net, shards: list[Path], spec: dict, dev, limit: int) -> dict:
    model.eval()
    agg: dict[str, list[float]] = {}

    def add(k, hit, nll):
        s = agg.setdefault(k, [0.0, 0.0, 0.0])
        s[0] += float(hit.sum())
        s[1] += float(nll.sum())
        s[2] += len(hit)

    seen = 0
    with torch.no_grad():
        for d in shards:
            b = load(d, spec)
            n = len(b["act"])
            for i in range(0, n, 8192):
                rows = np.arange(i, min(i + 8192, n))
                lp = logits(model, b, rows, dev)
                act = torch.from_numpy(b["act"][rows]).to(dev)
                hit = (lp.argmax(1) == act).cpu().numpy()
                nll = (-lp.gather(1, act[:, None])[:, 0]).cpu().numpy()
                add("all", hit, nll)
                pack, pick = b["obs"][rows, 0], b["obs"][rows, 1]
                skill = b["skill"][rows]
                for p in range(3):
                    m = pack == p
                    add(f"pack{p + 1}", hit[m], nll[m])
                for lo, hi in ((0, 1), (1, 5), (5, 9), (9, 15)):
                    m = (pick >= lo) & (pick < hi)
                    add(f"pick{lo + 1}-{hi}", hit[m], nll[m])
                m = (skill >= 58) & (skill != 255)
                add("top", hit[m], nll[m])
            seen += n
            if limit and seen >= limit:
                break
    model.train()
    return {k: {"top1": round(s[0] / max(s[2], 1), 4), "nll": round(s[1] / max(s[2], 1), 4), "n": int(s[2])}
            for k, s in agg.items()}


def atomic_save(obj, path: Path):
    tmp = path.with_suffix(".tmp")
    torch.save(obj, tmp)
    os.replace(tmp, path)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--data", type=Path, required=True)
    ap.add_argument("--run", type=Path, required=True)
    ap.add_argument("--epochs", type=int, default=2)
    ap.add_argument("--lr", type=float, default=3e-4)
    ap.add_argument("--minibatch", type=int, default=1024)
    ap.add_argument("--width", type=int, default=256)
    ap.add_argument("--blocks", type=int, default=6)
    ap.add_argument("--head", type=int, default=128)
    ap.add_argument("--residual", action=argparse.BooleanOptionalAction, default=True,
                    help="match the draft layer's ppo.py --residual (default on)")
    ap.add_argument("--ids", action=argparse.BooleanOptionalAction, default=True,
                    help="--no-ids: cards only through the card table (format-free; see model.py)")
    ap.add_argument("--ent-hidden", type=int, default=256)
    ap.add_argument("--skill-weight", type=float, default=0.0)
    ap.add_argument("--eval-limit", type=int, default=0, help="max held-out records per evaluation (0 = all)")
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--device", default="mps" if torch.backends.mps.is_available() else "cpu")
    a = ap.parse_args()

    signal.signal(signal.SIGINT, on_signal)
    signal.signal(signal.SIGTERM, on_signal)
    spec = json.loads((a.data / "spec.json").read_text())
    train = sorted((a.data / "train").glob("s[0-9]*"))
    test = sorted((a.data / "test").glob("s[0-9]*"))
    if not train:
        raise SystemExit(f"{a.data}/train: no shards")
    a.run.mkdir(parents=True, exist_ok=True)
    dev = torch.device(a.device)
    table = None
    if "entity" in spec:
        table = np.fromfile(a.data / "entities.f32", dtype=np.float32).reshape(spec["entity"]["n_rows"], -1)
    st_path = a.run / "state.pt"
    if st_path.exists():
        st = torch.load(st_path, weights_only=False, map_location="cpu")
        model = Net(spec, **st["arch"]).to(dev)
        model.load_state_dict(st["model"])
        if table is not None:
            model.set_entities(table)
        opt = torch.optim.Adam([p for n, p in model.named_parameters() if not n.startswith(("value", "critic", "hid_stem", "aux", "hsparse"))], lr=a.lr)
        opt.load_state_dict(st["opt"])
        epoch, pos, step = st["epoch"], st["pos"], st["step"]
        print(f"resumed: epoch {epoch} shard {pos} step {step}", flush=True)
    else:
        torch.manual_seed(a.seed)
        model = Net(spec, width=a.width, blocks=a.blocks, head=a.head, residual=a.residual, ids=a.ids,
                    ent_hidden=a.ent_hidden).to(dev)
        if table is not None:
            model.set_entities(table)
        opt = torch.optim.Adam([p for n, p in model.named_parameters() if not n.startswith(("value", "critic", "hid_stem", "aux", "hsparse"))], lr=a.lr)
        epoch, pos, step = 0, 0, 0
        (a.run / "config.json").write_text(json.dumps({**vars(a), "data": str(a.data), "run": str(a.run)}, indent=1))

    def save():
        atomic_save({"model": model.state_dict(), "arch": model.arch(), "opt": opt.state_dict(), "epoch": epoch,
                     "pos": pos, "step": step, "spec": spec, "source": "pretrain", "data": str(a.data)}, st_path)

    total_epochs = a.epochs
    while epoch < total_epochs and not STOP:
        order = np.random.default_rng(a.seed + epoch).permutation(len(train))
        # Cosine decay over the whole run, by shard.
        while pos < len(train) and not STOP:
            frac = (epoch * len(train) + pos) / (total_epochs * len(train))
            for g in opt.param_groups:
                g["lr"] = a.lr * 0.5 * (1 + np.cos(np.pi * frac))
            t0 = time.time()
            b = load(train[order[pos]], spec)
            n = len(b["act"])
            perm = np.random.default_rng(a.seed * 1000 + epoch * 100 + pos).permutation(n)
            tot = hits = cnt = 0.0
            for i in range(0, n, a.minibatch):
                rows = np.sort(perm[i:i + a.minibatch])
                lp = logits(model, b, rows, dev)
                act = torch.from_numpy(b["act"][rows]).to(dev)
                nll = -lp.gather(1, act[:, None])[:, 0]
                if a.skill_weight > 0:
                    s = b["skill"][rows].astype(np.float32)
                    s = np.where(s == 255, 50, s) / 100.0
                    w = torch.from_numpy(1 + a.skill_weight * np.maximum(0, s - 0.5) * 10).to(dev)
                    loss = (w * nll).sum() / w.sum()
                else:
                    loss = nll.mean()
                opt.zero_grad(set_to_none=True)
                loss.backward()
                torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
                opt.step()
                step += 1
                tot += float(nll.sum())
                hits += float((lp.argmax(1) == act).sum())
                cnt += len(rows)
                if STOP:
                    break
            if STOP:
                # Partial shard: redo it on resume (the weights already moved; harmless).
                save()
                break
            pos += 1
            save()
            print(f"epoch {epoch} shard {pos}/{len(train)}  nll {tot / cnt:.3f}  top1 {hits / cnt:.3f}  "
                  f"lr {opt.param_groups[0]['lr']:.2e}  {time.time() - t0:.0f}s", flush=True)
        if pos >= len(train):
            ev = evaluate(model, test, spec, dev, a.eval_limit)
            with open(a.run / "eval.jsonl", "a") as f:
                f.write(json.dumps({"epoch": epoch, "step": step, **ev}) + "\n")
            print(f"epoch {epoch} held-out: " + json.dumps(ev), flush=True)
            epoch, pos = epoch + 1, 0
            save()
            export(model, a.run / "net.safetensors", note=f"pretrain {a.data.name} epoch {epoch}", step=step)
    print("stopped" if STOP else "done", flush=True)


if __name__ == "__main__":
    main()
