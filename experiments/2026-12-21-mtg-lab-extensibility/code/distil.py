#!/usr/bin/env python3
# Copied verbatim from mtg/tools/distil.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Fresh play nets that learn to imitate a trained one, with or without per-card rows.

usage: python3.12 mtg/tools/distil.py --data DIR --teacher NET.safetensors --table TABLE.f32 --out DIR
           [--rows keep|none|half] [--chunks 16] [--epochs 4] [--lr 1e-3] [--batch 4096]
           [--enc relu|leaky|linear|norm] [--token-drop 0] [--wd 0] [--width 256] [--blocks 6] [--hide-score]
           [--seed 1] [--device mps]
       python3.12 mtg/tools/distil.py bake --student DIR/student.pt --from set:FDN --to set:DSK
           --out NET.safetensors [--drop-rows] [--cache DIR]

DATA is a gen_selfplay.py directory of the teacher's own games. The student
learns the teacher's full move probabilities at every decision (cross-entropy),
so it needs far fewer games than self-play training, and two students differ
only in how they are built. TABLE is the set's card table (`mtg-play entities`).

--rows is the question this was written for: does a net need one free vector
per card, or can it read cards from their rules text alone?
  keep   both, as the PPO trainer builds nets
  none   no per-card rows: a card is only its rules text, so the net can read
         cards of other sets (carry it with net_to_set.py --fill zero)
  half   per-card rows, hidden in half of the training states, so the text
         path also learns to work alone
--enc is the function after the text encoder's first layer. relu is what the
trainer and nn.rs use; its units die during training (c08 has 2 of 256 left
per card). leaky, linear and norm (layer norm, then GELU) can't die. Nets with
another function than relu are written for play by baking: each card's finished
vectors are stored, so nn.rs needs no change. `bake` does that for any set;
cards the student has rows for keep them (--drop-rows: none do, as a student
trained with --rows half saw half of its states).
--token-drop P hides each rules token of the table with probability P at every
step, and --wd adds weight decay to the text encoder (both against learning
single cards by heart). The format row is left out: with one set it is constant.

--hide-score: the student never sees the heuristic's score of an option (action
byte 66), which its teacher does see. Every option gets the same constant.

The last chunk is held out: DIR/result.json has the share of decisions with the
same first choice as the teacher and the mean KL divergence, with the rows
shown and hidden, and by kind of decision. DIR/net.safetensors is the student. DIR/state.pt is saved
every epoch and on Ctrl-C or SIGTERM; the same command then goes on from there.
"""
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
from safetensors import safe_open
from safetensors.torch import load_file

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "selfplay/train"))
from model import Net, export  # noqa: E402
from shards import DevRagged, Ragged, load_iteration  # noqa: E402

FIRST_CARD_ACTION = 64
SCORE = 66  # the heuristic's score in an option's features (play.rs, action_features)
NO_SCORE = 42  # its average in c08's games
STOP = {"now": False}


class Student(Net):
    """Net whose per-card rows can be hidden per state (`keep` [B], 0 or 1)."""

    token_drop = 0.0
    enc_kind = "relu"

    def _enc(self):
        t = self.table
        if self.training and self.token_drop > 0:
            t = t * (torch.rand_like(t) >= self.token_drop)
        h = self.ent1(t)
        if self.enc_kind == "relu":
            return F.relu(h)
        if self.enc_kind == "leaky":
            return F.leaky_relu(h, 0.1)
        if self.enc_kind == "norm":
            return F.gelu(F.layer_norm(h, (h.shape[1],)))
        return h

    def trunk_keep(self, obs_u8, sp, keep):
        h = self.stem(obs_u8.float() * self.obs_scale)
        ids, row = sp
        h = h + self._sparse_sum(self.sparse.weight, ids, row, h.shape[0], weight=keep[row])
        enc = self._enc()
        self._enc_cache = enc
        per_id = self.ent_out(enc).reshape(-1, self.width)
        h = F.relu(h + self._sparse_sum(per_id, ids, row, h.shape[0]))
        for b in self.blocks:
            h = b(h)
        return F.relu(self.ln_f(h))

    def logits_keep(self, z, ids, mask, act, keep):
        """policy_logits, with the id logits of card actions scaled by keep."""
        full = self.policy_logits(z, ids, mask, act)
        lg = self.policy(z).gather(1, ids)
        return full - lg * (ids >= FIRST_CARD_ACTION) * (1 - keep[:, None])


def bake(m: Student, table: np.ndarray, meta_spec: dict, out: Path, known: np.ndarray | None = None, note: str = "", step: int = 0):
    """Write student `m` for the set of `table` (one row per card id, then the
    format row) as a file nn.rs plays exactly, whatever its --enc is: each
    card's text vectors are added to its rows, and the text encoder becomes a
    lookup of the action vectors. known[i]: the student's own id of card i,
    or -1 for a card it has no rows for (None: the training set itself)."""
    from safetensors.torch import save_file
    n = len(table) - 1
    known = np.arange(n) if known is None else known
    with torch.no_grad():
        m = m.cpu().eval()
        m.table = torch.from_numpy(table[:, :m.ent1.in_features].copy())
        enc = m._enc()[:n]
        sd = {k: v.detach().clone().float() for k, v in m.state_dict().items() if k.startswith(("stem.", "blocks.", "ln_f.", "policy.", "value1.", "value2.", "sparse.", "act_q.", "act1.", "act2."))}
        have = torch.from_numpy(known >= 0)
        src = torch.from_numpy(np.maximum(known, 0))
        def rows(x, per):
            y = x.reshape(-1, per, *x.shape[1:])[src]
            return (y * have.reshape(-1, *[1] * (y.dim() - 1))).reshape(n * per, *x.shape[1:])
        z = m.ent["sparse_div"]
        sd["sparse.weight"] = rows(sd["sparse.weight"], z) + m.ent_out(enc).reshape(n * z, -1)
        f, k = m.ent["action_offset"], m.ent["action_div"]
        for name in ("policy.weight", "policy.bias"):
            sd[name] = torch.cat([sd[name][:f], rows(sd[name][f:], k)])
        # ent1 maps card i's table row to unit i alone (cards with the same row
        # share a unit): on card i's own direction, +1 where a column is at its
        # highest and -1 where it is at its lowest, no other card gets as far.
        t = table[1:n, :m.ent1.in_features]
        uniq, inv = np.unique(t, axis=0, return_inverse=True)
        inv = inv.ravel()
        hi, lo = uniq.max(0), uniq.min(0)
        W = np.where(hi > lo, (uniq == hi) * 1.0 - (uniq == lo) * 1.0, 0.0).astype(np.float64)
        with np.errstate(all="ignore"):  # numpy 2 on macOS warns for nothing here
            reach = np.einsum("ij,ij->i", W, uniq)
            others = W @ uniq.T.astype(np.float64)
        np.fill_diagonal(others, -np.inf)
        gap = (reach - others.max(1))[:, None]
        assert (gap > 1e-3).all(), "two cards can't be told apart by the highest and lowest values of the table"
        W = W / gap
        u = len(uniq)
        act = m.ent_act(enc)
        first = np.array([np.flatnonzero(inv == i)[0] for i in range(u)])
        sd["ent1.weight"] = torch.from_numpy(W).float()
        sd["ent1.bias"] = torch.from_numpy(1.0 - reach / gap[:, 0]).float()
        sd["ent_act.weight"], sd["ent_act.bias"] = (act[1:][first] - act[0]).T.contiguous(), act[0].clone()
        sd["ent_out.weight"], sd["ent_out.bias"] = torch.zeros(z * m.width, u), torch.zeros(z * m.width)
        sd["ent_ctx.weight"], sd["ent_ctx.bias"] = torch.zeros(m.width, u), torch.zeros(m.width)
        got = torch.relu(torch.from_numpy(t) @ sd["ent1.weight"].T + sd["ent1.bias"]) @ sd["ent_act.weight"].T + act[0]
        off = float((got - act[1:]).abs().max())
    s = meta_spec
    meta = {"format": "selfplay-mlp", "residual": "0", "step": str(step), "note": note, "width": str(m.width), "blocks": str(m.n_blocks), "mode": str(getattr(m, "mode", 0)),
            **{k: str(s[k]) for k in ("game", "encoder_version", "rules_version", "d_obs", "n_actions", "max_players", "n_sparse", "d_action")}}
    tmp = out.with_name(out.name + ".tmp")
    save_file({k: v.contiguous() for k, v in sd.items()}, str(tmp), metadata=meta)
    os.replace(tmp, out)
    return off


def bake_main(argv):
    from types import SimpleNamespace

    from net_to_set import card_list
    ap = argparse.ArgumentParser(prog="distil.py bake")
    ap.add_argument("--student", type=Path, required=True)
    ap.add_argument("--from", dest="src", default="set:FDN")
    ap.add_argument("--to", required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--drop-rows", action="store_true")
    ap.add_argument("--cache")
    ap.add_argument("--names-bin", default=str(REPO / "mtg/target.nosync/release/mtg-17l"))
    ap.add_argument("--table-bin", default=str(REPO / "mtg/data.nosync/heur-lab/bin/mtg-play7"))
    a = ap.parse_args(argv)
    import subprocess
    env = {k: v for k, v in os.environ.items() if k not in ("MTG_EVENTS", "MTG_HUMAN_DECKS", "MTG_HUMAN_POOLS", "MTG_DECK_MODEL")}
    spec = {f: json.loads(subprocess.run([a.table_bin, "spec"], env={**env, "MTG_FORMAT": f}, capture_output=True, text=True, check=True).stdout) for f in {a.src, a.to}}
    ns = SimpleNamespace(cache=a.cache, names_bin=a.names_bin, table_bin=a.table_bin)
    sn, _ = card_list(a.src, ns)
    tn, tt = card_list(a.to, ns)
    s = torch.load(a.student, map_location="cpu", weights_only=False)
    m = Student(spec[a.src], width=s["width"], blocks=s["blocks"], head=128, residual=False, critic_dense=64, mode=s.get("mode", 0))
    m.load_state_dict(s["model"])
    m.enc_kind = s["enc"]
    where = {} if a.drop_rows else {n: i for i, n in enumerate(sn)}
    known = np.array([where.get(n, -1) for n in tn])
    a.out.parent.mkdir(parents=True, exist_ok=True)
    table = np.concatenate([tt, np.zeros((1, tt.shape[1]), dtype=np.float32)])
    off = bake(m, table, spec[a.to], a.out, known, note=f"{a.student.parent.name} ({s['enc']}, rows {s['rows']}), {a.src} -> {a.to}")
    print(json.dumps({"out": str(a.out), "to": a.to, "cards": len(tn) - 1, "with_rows": int((known > 0).sum()), "bake_error": off}))


def load_net(path, spec, table, dev, cls=Net):
    m = cls(spec, width=256, blocks=6, head=128, residual=False, critic_dense=64)
    bad = m.load_state_dict(load_file(path), strict=False).unexpected_keys
    assert not bad, bad
    m.set_entities(table)
    return m.to(dev).eval()


class Data:
    """Decisions of some chunks on the device, with the teacher's log-probabilities."""

    def __init__(self, dirs, spec, teacher, dev, hide_score=False):
        keep = ("obs", "nlegal", "legal", "nsp", "sp", "afeat", "kind")
        parts = []
        for d in dirs:
            b = load_iteration(d, spec)
            parts.append({k: (b[k].astype(np.int32) if k in ("legal", "sp") else b[k]) for k in keep})
        b = {k: np.concatenate([p[k] for p in parts]) for k in keep}
        del parts
        self.n, self.dev, self.kind = len(b["nlegal"]), dev, b["kind"]
        self.obs = torch.from_numpy(b["obs"]).to(dev)
        self.afeat = torch.from_numpy(b["afeat"]).to(dev)
        self.sp = DevRagged(Ragged(b["sp"], b["nsp"]), dev)
        self.legal = DevRagged(Ragged(b["legal"], b["nlegal"]), dev)
        self.pos = DevRagged(Ragged(np.arange(len(b["legal"]), dtype=np.int32), b["nlegal"]), dev)
        self.logp = torch.zeros(len(b["legal"]), device=dev)
        with torch.no_grad():
            for i in range(0, self.n, 8192):
                rows = np.arange(i, min(self.n, i + 8192))
                x = self.batch(rows)
                z = teacher.trunk(x["obs"], x["sp"])
                lp = torch.log_softmax(teacher.policy_logits(z, x["ids"], x["mask"], x["act"]), 1)
                self.logp[x["at"]] = lp[x["row"], x["col"]]
        if hide_score:
            self.afeat[:, SCORE] = NO_SCORE

    def batch(self, rows):
        r = torch.from_numpy(rows).to(self.dev)
        v, sr = self.sp.take(rows, r)[:2]
        l, row, col, w = self.legal.take(rows, r)
        at = self.pos.take(rows, r)[0].long()
        ids = torch.zeros(len(rows), w, dtype=torch.long, device=self.dev)
        mask = torch.zeros(len(rows), w, dtype=torch.bool, device=self.dev)
        ids[row, col] = l.long()
        mask[row, col] = True
        return {"obs": self.obs[r], "sp": (v.long(), sr), "ids": ids, "mask": mask, "row": row, "col": col, "at": at, "act": (self.afeat[at], row, col)}

    def target(self, x):
        t = torch.full(x["mask"].shape, -1e9, device=self.dev)
        t[x["row"], x["col"]] = self.logp[x["at"]]
        return t


def loss_of(m, data, x, keep):
    q = torch.log_softmax(m.logits_keep(m.trunk_keep(x["obs"], x["sp"], keep), x["ids"], x["mask"], x["act"], keep), 1)
    p = data.target(x)
    kl = (p.exp() * (p - q).masked_fill(~x["mask"], 0)).sum(1)
    return kl, (p.argmax(1) == q.argmax(1)).float()


def test(m, data, shown: float, by_kind=False):
    m.eval()
    kls, same = [], []
    with torch.no_grad():
        for i in range(0, data.n, 8192):
            x = data.batch(np.arange(i, min(data.n, i + 8192)))
            kl, s = loss_of(m, data, x, torch.full((len(x["obs"]),), shown, device=data.dev))
            kls.append(kl.cpu()); same.append(s.cpu())
    m.train()
    kl, same = torch.cat(kls), torch.cat(same)
    ci = lambda t: round(float(1.96 * t.std() / len(t) ** 0.5), 4)  # noqa: E731
    out = {"same_choice": round(float(same.mean()), 4), "same_ci": ci(same), "kl": round(float(kl.mean()), 4), "kl_ci": ci(kl), "decisions": len(kl)}
    if by_kind:
        out["by_kind"] = {}
        for i in np.unique(data.kind):
            w = torch.from_numpy(data.kind == i)
            out["by_kind"][int(i)] = {"same_choice": round(float(same[w].mean()), 4), "same_ci": ci(same[w]), "kl": round(float(kl[w].mean()), 4), "kl_ci": ci(kl[w]), "decisions": int(w.sum())}
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--data", type=Path, required=True)
    ap.add_argument("--teacher", required=True)
    ap.add_argument("--table", required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--rows", choices=("keep", "none", "half"), default="keep")
    ap.add_argument("--chunks", type=int, default=16)
    ap.add_argument("--epochs", type=int, default=4)
    ap.add_argument("--batch", type=int, default=4096)
    ap.add_argument("--lr", type=float, default=1e-3)
    ap.add_argument("--enc", choices=("relu", "leaky", "linear", "norm"), default="relu")
    ap.add_argument("--token-drop", type=float, default=0.0)
    ap.add_argument("--wd", type=float, default=0.0)
    ap.add_argument("--width", type=int, default=256)
    ap.add_argument("--blocks", type=int, default=6)
    ap.add_argument("--hide-score", action="store_true")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--device", default="mps")
    ap.add_argument("--max-steps", type=int, default=None, help="for a quick test")
    a = ap.parse_args()
    for s in (signal.SIGTERM, signal.SIGINT):
        signal.signal(s, lambda *_: STOP.update(now=True))
    a.out.mkdir(parents=True, exist_ok=True)
    if (a.out / "result.json").exists():
        print((a.out / "result.json").read_text()); return
    if a.device == "mps":
        torch.mps.set_per_process_memory_fraction(0.3)
    dev = torch.device(a.device)
    spec = json.loads((a.data / "spec.json").read_text())
    table = np.fromfile(a.table, dtype=np.float32)
    teacher = load_net(a.teacher, spec, table, dev)
    dirs = sorted(d for d in a.data.glob("c[0-9]*") if (d / "done").exists())[:a.chunks + 1]
    t0 = time.time()
    held = Data(dirs[-1:], spec, teacher, dev, a.hide_score)
    data = Data(dirs[:-1], spec, teacher, dev, a.hide_score)
    print(f"{len(dirs) - 1} chunks: {data.n} decisions to learn, {held.n} held out; loaded in {time.time() - t0:.0f} s", flush=True)

    torch.manual_seed(a.seed)
    with safe_open(a.teacher, "np") as f:  # the student is asked for its decisions the way its teacher was
        mode = int((f.metadata() or {}).get("mode", 0))
    m = Student(spec, width=a.width, blocks=a.blocks, head=128, residual=False, critic_dense=64, mode=mode)
    m.token_drop, m.enc_kind = a.token_drop, a.enc
    m.set_entities(table)
    with torch.no_grad():
        for p in (m.ent_ctx.weight, m.ent_ctx.bias):
            p.zero_()
        if a.rows == "none":
            m.sparse.weight.zero_()
    m.to(dev).train()
    used = [p for n, p in m.named_parameters() if n.startswith(("stem.", "blocks.", "ln_f.", "policy.", "sparse.", "act"))]
    text = [p for n, p in m.named_parameters() if n.startswith(("ent1.", "ent_out.", "ent_act."))]
    opt = torch.optim.AdamW([{"params": used, "weight_decay": 0.0}, {"params": text, "weight_decay": a.wd}], lr=a.lr)
    per = data.n // a.batch
    total = min(per * a.epochs, a.max_steps or 10**9)
    step, log, st = 0, [], a.out / "state.pt"
    if st.exists():
        s = torch.load(st, map_location="cpu", weights_only=False)
        m.load_state_dict(s["model"]); opt.load_state_dict(s["opt"]); step, log = s["step"], s["log"]
        print(f"going on from step {step}", flush=True)

    def save():
        torch.save({"model": m.state_dict(), "opt": opt.state_dict(), "step": step, "log": log}, st.with_suffix(".tmp"))
        os.replace(st.with_suffix(".tmp"), st)

    t0, recent = time.time(), []
    while step < total and not STOP["now"]:
        e, k = divmod(step, per)
        if k == 0 or not recent:
            order = np.random.default_rng([a.seed, e]).permutation(data.n)
        for g in opt.param_groups:
            g["lr"] = a.lr * min(1, (step + 1) / 100) * (0.02 + 0.98 * 0.5 * (1 + np.cos(np.pi * step / total)))
        x = data.batch(np.sort(order[k * a.batch:(k + 1) * a.batch]))
        n = len(x["obs"])
        keep = {"keep": torch.ones(n, device=dev), "none": torch.zeros(n, device=dev)}.get(a.rows)
        if keep is None:
            keep = (torch.rand(n, device=dev) < 0.5).float()
        kl, same = loss_of(m, data, x, keep)
        opt.zero_grad(set_to_none=True)
        kl.mean().backward()
        torch.nn.utils.clip_grad_norm_(m.parameters(), 1.0)
        opt.step()
        step += 1
        recent.append(kl.detach().mean())
        if step % per == 0 or step == total:
            row = {"step": step, "epoch": round(step / per, 2), "train_kl": round(float(torch.stack(recent[-200:]).mean()), 4), "secs": round(time.time() - t0),
                   "held_out": test(m, held, 0.0 if a.rows == "none" else 1.0)}
            log.append(row)
            print(json.dumps(row), flush=True)
            save()
            if dev.type == "mps":
                torch.mps.empty_cache()
    if STOP["now"]:
        save(); print(f"stopped at step {step}; the same command goes on", flush=True); sys.exit(130)
    if a.rows == "none":
        with torch.no_grad():
            m.sparse.weight.zero_(); m.policy.weight[FIRST_CARD_ACTION:] = 0; m.policy.bias[FIRST_CARD_ACTION:] = 0
    with torch.no_grad():
        on = (m.eval()._enc()[1:-1].abs() > 1e-6).float().sum(1)
    res = {"rows": a.rows, "enc": a.enc, "token_drop": a.token_drop, "wd": a.wd, "steps": step, "learned_from": data.n, "log": log, "hide_score": a.hide_score, "rows_hidden": test(m, held, 0.0, True),
           "active_units_per_card": round(float(on.mean()), 1), "cards_without_active_unit": int((on == 0).sum())}
    if a.rows != "none":
        res["rows_shown"] = test(m, held, 1.0, True)
    if a.hide_score:  # in play the byte is there: fold the constant into the bias and ignore the input
        with torch.no_grad():
            m.act1.bias += m.act1.weight[:, SCORE] * NO_SCORE * spec["action_scale"][SCORE]
            m.act1.weight[:, SCORE] = 0
    torch.save({"model": m.state_dict(), "enc": a.enc, "rows": a.rows, "width": a.width, "blocks": a.blocks, "mode": mode}, a.out / "student.pt")
    note = f"imitates {Path(a.teacher).stem}, rows {a.rows}, enc {a.enc}, token-drop {a.token_drop}" + (", no heuristic score" if a.hide_score else "")
    if a.enc == "relu":
        export(m, a.out / "net.safetensors", note=note, step=step)
    else:
        res["bake_error"] = bake(m, table.reshape(spec["entity"]["n_rows"], -1), spec, a.out / "net.safetensors", note=note, step=step)
    (a.out / "result.json").write_text(json.dumps(res, indent=1))
    print(json.dumps({k: v for k, v in res.items() if k != "log"}), flush=True)


if __name__ == "__main__":
    bake_main(sys.argv[2:]) if sys.argv[1:2] == ["bake"] else main()
