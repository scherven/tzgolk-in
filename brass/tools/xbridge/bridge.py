#!/usr/bin/env python3
"""Play BrassZero (script-amv/brasszero, Apache-2.0) inside our Brass engine,
for benchmarking only. Nothing of theirs is copied into this repository:
their checkout, checkpoints and Python environment live in
brass/external.nosync/ (git-ignored), and this script imports their engine
(`brass`) and agent loader (`brass_rl.agent`) at run time only.

Run with THEIR interpreter, from the repo root:

    X=brass/external.nosync/brasszero
    PYTHONPATH=$X/engine/tools:$X/training:$X/players/search \\
      $X/training/.venv/bin/python brass/tools/xbridge/bridge.py \\
        --seats bz:788 ours:bot:greedy ours:bot:greedy ours:bot:greedy --deals 10

Seats: `bz:UPDATE` = their checkpoint brass/external.nosync/ckpt/update-UPDATE
(argmax), `bzgreedy` = their engine's GreedyBot, `ours:SPEC` = our agent (an
arena spec: bot:greedy, net:PATH, search:PATH@...). Each deal is played once
per seat rotation, as in our arena.

How it works:
- Our engine (brass/ai brass-xserve, a JSON-lines server) is the referee and
  owns all chance (the dealer's fixed card order).
- Their engine is a mirror. It starts from our deal, written into their state
  JSON with `Game.from_json`. Every move is applied to both engines. At the
  Rail Era reshuffle, their deck and hands are overwritten with ours (hidden
  information only, so their agents' public history is unchanged).
- Moves are translated by effect, not field by field. Both states reduce to
  one summary: board, markets, money, VP, income, hands, tiles left, whose
  turn and what is pending.
  - Their move M -> our action sequence: the one of our "segments" (every way
    to complete the step, from brass-xserve) whose resulting summary equals
    that of their state after M.
  - Our segment -> their move: the legal move whose result matches.
  - Single-option steps that one engine skips are applied on their side
    before comparing.
- Each move is therefore also a rules check between the two engines. Games
  where no match exists are aborted and counted, never patched.
"""

from __future__ import annotations

import argparse
import os
import json
import subprocess
import sys
import time
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
EXT = ROOT / "brass" / "external.nosync"
XSERVE = ROOT / "brass" / "ai" / "target" / "release" / "brass-xserve"

import brass  # their native engine (from their venv)  # noqa: E402

CD = brass.component_data()
CD = json.loads(CD) if isinstance(CD, str) else CD

# Industries: our index order -> their names.
OUR_IND = ["cotton", "coal", "iron", "manufacturer", "pottery", "brewery"]
THEIR_IND = CD["industries"]
MKIND = {1: "blank", 2: "cotton", 3: "manufacturer", 4: "pottery", 5: "any"}
CARD_IND = {20: "iron", 21: "coal", 22: "pottery", 23: "brewery", 24: "cotton-or-manufacturer"}
PHASE = {"ChooseAction": "act", "SecondRail": "network_more", "DevelopMore": "develop_more",
         "SellMore": "sell_more", "BonusDevelop": "gloucester"}

# Mat levels per industry in mat order (their tiles table == our MAT, checked at start).
LEVELS = {i: [] for i in THEIR_IND}
for t in CD["tiles"]:
    LEVELS[t["industry"]] += [t["level"]] * t["count"]


def card_theirs(c: int):
    if c < 20:
        return {"location": c}
    if c in CARD_IND:
        return {"industry": CARD_IND[c]}
    return "wild-location" if c == 25 else "wild-industry"


def ckey(card) -> str:
    return json.dumps(card, sort_keys=True)


def counts_to_cards(counts) -> list:
    return [card_theirs(c) for c, k in enumerate(counts) for _ in range(k)]


def mat_remaining(mat) -> list:
    out = []
    for ind in THEIR_IND:
        gone = mat[OUR_IND.index(ind)]
        rem = Counter(LEVELS[ind][gone:])
        out.append([rem.get(lv, 0) for lv in range(1, 9)])
    return out


# ---------------------------------------------------------------- summaries
#
# Their engine discards the action's card when the action starts; ours when
# it ends (after any "more" follow-ups). So at a follow-up boundary the
# mover's hand is left out; the next full boundary checks it.

MORE = {"network_more", "develop_more", "sell_more", "gloucester"}


def loosen(d: dict) -> dict:
    if d["phase"] in MORE:
        d["players"] = [pl[:5] if i == d["mover"] else pl for i, pl in enumerate(d["players"])]
    return d

def summary_ours(s: dict) -> dict:
    over = s["over"]
    fr = s["frame"]
    phase = "over" if over else (("shortfall", fr["shortfall"]["p"], fr["shortfall"]["owed"]) if isinstance(fr, dict) else fr)
    return loosen({
        "mover": None if over else s["mover"], "phase": phase, "era": s["era"],
        "slots": [None if x is None else (x["owner"], OUR_IND[x["ind"]], x["level"], x["flipped"], x["cubes"]) for x in s["slots"]],
        "links": s["links"], "coal": s["coal"], "iron": s["iron"], "mbeer": list(s["mbeer"]),
        "players": [(p["money"], p["vp"], p["inc"], p["spent"], mat_remaining(p["mat"]),
                     sorted(ckey(c) for c in counts_to_cards(p["hand"]))) for p in s["players"]],
        "deck": sorted(ckey(c) for c in counts_to_cards(s["deck"])),
    })


def summary_theirs(g) -> dict:
    s = json.loads(g.to_json())
    over = g.is_over()
    ph = s["phase"]
    phase = "over" if over else (("shortfall", ph["Shortfall"]["player"], ph["Shortfall"]["owed"]) if isinstance(ph, dict) else PHASE.get(ph, ph))
    return loosen({
        "mover": None if over else g.current_player(), "phase": phase, "era": 0 if s["era"] == "canal" else 1,
        "slots": [None if x is None else (x["owner"], x["industry"], x["level"], x["flipped"], x["resources"]) for x in s["slots"]],
        "links": s["links"], "coal": s["coal_market"], "iron": s["iron_market"], "mbeer": list(s["merchant_beer"]),
        "players": [(p["money"], p["vp"], p["income_space"], p["spent"], p["mat_remaining"], sorted(ckey(c) for c in p["hand"]))
                    for p in s["players"]],
        "deck": sorted(ckey(c) for c in s["deck"]),
    })


def same(target: dict, got: dict) -> bool:
    """Equal summaries; across the Canal->Rail reshuffle (each engine shuffles
    with its own RNG) hands and deck are left out, then re-mirrored."""
    fresh = target.get("fresh")
    target = {k: v for k, v in target.items() if k != "fresh"}
    if target == got:
        return True
    if fresh and target["era"] == 1 and got["era"] == 1:
        strip = lambda d: {**d, "deck": None, "players": [pl[:5] for pl in d["players"]]}
        return strip(target) == strip(got)
    return False


def summary_seg(st: dict, era0: int) -> dict:
    d = summary_ours(st)
    d["fresh"] = st["era"] != era0
    return d


def diff(a: dict, b: dict) -> str:
    out = []
    for k in a:
        if k in b and a[k] != b[k]:
            if isinstance(a[k], list) and isinstance(b[k], list) and len(a[k]) == len(b[k]):
                d = [(i, x, y) for i, (x, y) in enumerate(zip(a[k], b[k])) if x != y][:3]
                out.append(f"{k}: {d}")
            else:
                out.append(f"{k}: ours {a[k]!r:.200} theirs {b[k]!r:.200}")
    return "; ".join(out)


# ------------------------------------------------------------------ mirroring

def mirror(s: dict, template) -> "brass.Game":
    """Their game in our deal's starting position (start of an era)."""
    t = json.loads(template.to_json())
    t["turn_order"] = list(s["order"])
    t["turn_idx"] = s["turn"]
    t["actions_left"] = s["actions"]
    t["merchant_tiles"] = [MKIND[k] for k in s["mtile"]]
    t["merchant_beer"] = list(s["mbeer"])
    t["coal_market"], t["iron_market"] = s["coal"], s["iron"]
    t["deck"] = [card_theirs(c) for c in reversed(s["future"])]  # their top = the end
    for i, p in enumerate(s["players"]):
        tp = t["players"][i]
        tp["hand"] = counts_to_cards(p["hand"])
        tp["discard"] = [] if p["facedown"] is None else [card_theirs(p["facedown"])]
    return brass.Game.from_json(json.dumps(t))


def reseed_rail(g, s: dict) -> "brass.Game":
    """After the Canal->Rail reshuffle: their deck and hands := ours."""
    t = json.loads(g.to_json())
    t["deck"] = [card_theirs(c) for c in reversed(s["future"])]
    for i, p in enumerate(s["players"]):
        t["players"][i]["hand"] = counts_to_cards(p["hand"])
        t["players"][i]["discard"] = []
    return brass.Game.from_json(json.dumps(t))


# ------------------------------------------------------------------- engines

class Ours:
    def __init__(self):
        self.p = subprocess.Popen([str(XSERVE)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)

    def __call__(self, **req) -> dict:
        self.p.stdin.write(json.dumps(req) + "\n")
        self.p.stdin.flush()
        r = json.loads(self.p.stdout.readline())
        if "error" in r:
            raise RuntimeError(r["error"])
        return r


class Mismatch(RuntimeError):
    pass


def is_shortfall(phase) -> bool:
    return isinstance(phase, tuple) and phase[0] == "shortfall"


def block_view(d: dict) -> dict:
    """During end-of-round income the two engines pay seats in a different
    order (theirs: seat order; ours: turn order), so money, VP, mover and
    phase only agree once every shortfall is settled."""
    if not is_shortfall(d["phase"]):
        return d
    return {**d, "mover": None, "phase": "shortfall", "players": [(None, None) + tuple(pl[2:]) for pl in d["players"]]}


def matches(target: dict, h) -> bool:
    got = summary_theirs(h)
    if same(target, got):
        return True
    if is_shortfall(target["phase"]) and is_shortfall(got["phase"]):
        return same(block_view(target), block_view(got))
    return False


def step(g, mv, events: list):
    """Apply one of their moves to `g`, recording (actor, move, public json)."""
    actor = g.current_player()
    g.apply(mv)
    events.append((actor, mv, g.observation(actor).public_json()))


def advance_forced(g, target: dict | None, events: list):
    """Apply their single-option steps while the summaries still differ."""
    while not g.is_over() and (target is None or not matches(target, g)):
        ms = g.legal_moves()
        if len(ms) != 1 or is_shortfall(summary_theirs(g)["phase"]):
            return
        step(g, ms[0], events)


def expand(gg, ev, target, depth=0):
    """Their move sequences from `gg` that reach `target`. A Gloucester bonus
    (their BonusDevelop phase) is a separate move of theirs but part of the
    sale's segment for us."""
    out = []
    for mv in gg.legal_moves():
        h = gg.clone()
        ev2 = list(ev)
        step(h, mv, ev2)
        advance_forced(h, target, ev2)
        if matches(target, h):
            out.append((h, ev2))
        elif depth < 2 and not h.is_over() and summary_theirs(h)["phase"] == "gloucester":
            out += expand(h, ev2, target, depth + 1)
    return out


def nearest(gg, target) -> str:
    best = []
    for mv in gg.legal_moves():
        h = gg.clone()
        h.apply(mv)
        advance_forced(h, target, [])
        d = diff(target, summary_theirs(h))
        best.append((len(d), d, mv))
    best.sort()
    return "\n  ".join(f"{m}: {d}" for _, d, m in best[:3])


def play_game(ours: Ours, deal: int, seats: list, agents: dict, template, stats: Counter):
    s = ours(cmd="new", deal=deal, n=4)
    g = mirror(s, template)
    if summary_ours(s) != summary_theirs(g):
        raise Mismatch("setup: " + diff(summary_ours(s), summary_theirs(g)))
    initial = g.observation(0).public_json()
    for seat, a in agents.items():
        a.reset(seat, initial)
    ply = 0
    reseeded = False

    def broadcast(events):
        nonlocal ply
        for actor, mv, pub in events:
            ply += 1
            ev = PublicEvent(ply, actor, mv, pub)
            for a in agents.values():
                a.observe_public(ev)

    def their_choice(p, gg):
        if seats[p] == "bzgreedy":
            return gg.legal_moves()[bots[p].act(gg.observation(p))]
        obs = gg.observation(p)
        return obs.legal_moves()[agents[p].act(obs)]

    def shortfall_block():
        """Settle every shortfall. Each engine asks its own players in its own
        order; a choice made in one engine is queued for the other."""
        nonlocal s
        q_ours = {i: [] for i in range(4)}    # slots to remove in our engine
        q_theirs = {i: [] for i in range(4)}  # ... in theirs
        while True:
            po = s["frame"]["shortfall"]["p"] if isinstance(s["frame"], dict) and not s["over"] else None
            ph = summary_theirs(g)["phase"]
            pt = ph[1] if is_shortfall(ph) else None
            if os.environ.get("BRIDGE_DEBUG"):
                print(f"  shortfall: ours p={po} money={[pl['money'] for pl in s['players']]} q_ours={q_ours} | "
                      f"theirs p={pt} money={[pl['money'] for pl in json.loads(g.to_json())['players']]} q_theirs={q_theirs}", file=sys.stderr)
            if po is None and pt is None:
                return
            ev = []
            if pt is not None and q_theirs[pt]:
                slot = q_theirs[pt].pop(0)
                mv = next((m for m in g.legal_moves() if json.loads(m)["ShortfallRemove"]["slot"] == slot), None)
                if mv is None:
                    raise Mismatch(f"shortfall: seat {pt} cannot remove slot {slot} in their engine")
                step(g, mv, ev)
            elif po is not None and q_ours[po]:
                slot = q_ours[po].pop(0)
                seg = next(sg for sg in ours(cmd="segments")["segments"] if sg.get("remove") == slot)
                s = ours(cmd="apply", actions=seg["actions"])
            elif pt is not None and not seats[pt].startswith("ours:"):
                mv = their_choice(pt, g)
                q_ours[pt].append(json.loads(mv)["ShortfallRemove"]["slot"])
                step(g, mv, ev)
            elif po is not None and seats[po].startswith("ours:"):
                r = ours(cmd="play", agent=seats[po][5:])
                s = r["state"]
                q_theirs[po] += r["removes"]  # not a before/after diff: an era end clears tiles too
            else:
                raise Mismatch(f"shortfall order deadlock (ours waits on seat {po}, theirs on {pt})")
            broadcast(ev)
        stats["shortfall_blocks"] += 1

    while not s["over"]:
        before_move = (s, json.loads(g.to_json()))
        p = s["mover"]
        era0 = s["era"]
        kind = seats[p]
        if kind.startswith("ours:"):
            # Play our whole action (through its follow-ups), then find their
            # move sequence step by step, keeping every candidate that fits.
            steps = []
            while True:
                r = ours(cmd="play", agent=kind[5:])
                s = r["state"]
                steps.append(r)
                if s["over"] or s["mover"] != p or not isinstance(s["frame"], str) or s["frame"] not in MORE:
                    break
            frontier = [(g, [])]
            for r in steps:
                target = summary_seg(r["state"], era0)
                nxt = [c for gg, ev in frontier for c in expand(gg, ev, target)]
                if not nxt:
                    raise Mismatch(f"our segment {r['actions']} has no matching move of theirs; nearest:\n  "
                                   + nearest(frontier[0][0], target))
                frontier = nxt
            g, events = frontier[0]
            stats["moves_ours"] += 1
        else:
            # Their move(s): a Gloucester bonus is asked for after the sale is seen.
            events = []
            while True:
                ev = []
                step(g, their_choice(p, g), ev)
                broadcast(ev)
                events += ev
                if g.is_over() or g.current_player() != p or summary_theirs(g)["phase"] != "gloucester":
                    break
            segs = ours(cmd="segments")["segments"]
            tail = []
            match = None
            for _ in range(4):
                match = next((sg for sg in segs if matches(summary_seg(sg["state"], era0), g)), None)
                ms = g.legal_moves() if not g.is_over() else []
                if match is not None or len(ms) != 1:
                    break
                step(g, ms[0], tail)
            if match is None:
                raise Mismatch(f"their moves {[e[1] for e in events]} match none of our {len(segs)} segments")
            s = ours(cmd="apply", actions=match["actions"])
            events = tail
            stats["moves_theirs"] += 1
        broadcast(events)
        tail = []
        advance_forced(g, summary_ours(s), tail)  # our engine may skip their forced steps
        broadcast(tail)
        if is_shortfall(summary_ours(s)["phase"]) or is_shortfall(summary_theirs(g)["phase"]):
            shortfall_block()
            tail = []
            advance_forced(g, summary_ours(s), tail)
            broadcast(tail)
        # Rail Era reshuffle: once BOTH engines are in it (theirs may only get
        # there in a forced step after the move), their deck and hands := ours.
        if not reseeded and not s["over"] and s["era"] == 1 and summary_theirs(g)["era"] == 1:
            g = reseed_rail(g, s)
            reseeded = True
        if summary_ours(s) != summary_theirs(g):
            if os.environ.get("BRIDGE_DUMP"):
                with open(os.environ["BRIDGE_DUMP"], "a") as f:
                    f.write(json.dumps({"ours": summary_ours(s), "theirs": summary_theirs(g), "raw_ours": s,
                                        "theirs_json": json.loads(g.to_json()),
                                        "before_ours": before_move[0], "before_theirs": before_move[1]}, default=str) + "\n")
            raise Mismatch(f"after a move (era {s['era']} round {s.get('round')} seat {p} {kind}, era at move start {era0}): "
                           + diff(summary_ours(s), summary_theirs(g)))
    vp_ours = [pl["vp"] for pl in s["players"]]
    vp_theirs = list(g.vp())
    if vp_ours != vp_theirs:
        raise Mismatch(f"final VP differ: ours {vp_ours} theirs {vp_theirs}")
    return vp_ours


bots: dict = {}


def main():
    global PublicEvent
    ap = argparse.ArgumentParser()
    ap.add_argument("--seats", nargs=4, required=True)
    ap.add_argument("--deals", type=int, default=10)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--out", default=None, help="append one JSON line per game")
    ap.add_argument("--record", default=None, help="append each game with its full action list (our ids), for the GUI's replays")
    a = ap.parse_args()
    from brass_ai.events import PublicEvent as PE  # their public-event type
    PublicEvent = PE
    # Their tile table must equal ours (the mapping assumes it).
    template = brass.Game(0)
    ours = Ours()
    stats = Counter()
    per_label = {}
    t0 = time.time()
    out = open(a.out, "a") if a.out else None
    for d in range(a.deals):
        deal = (a.seed * 1_000_003 + d) & ((1 << 63) - 1)
        for rot in range(4):
            seats = [a.seats[(i - rot) % 4] for i in range(4)]
            agents = {}
            bots.clear()
            for i, k in enumerate(seats):
                if k.startswith("bz:"):
                    from brass_rl.agent import load_agent  # their loader (weights_only=True)
                    agents[i] = load_agent(EXT / "ckpt" / f"update-{int(k[3:]):04d}", seed=deal + i, mode="argmax")
                elif k == "bzgreedy":
                    bots[i] = brass.GreedyBot(deal + i)
            try:
                vp = play_game(ours, deal, seats, agents, template, stats)
            except Mismatch as e:
                stats["aborted"] += 1
                print(f"deal {d} rot {rot}: ABORTED {e}", file=sys.stderr)
                continue
            stats["games"] += 1
            for i, k in enumerate(seats):
                others = [vp[j] for j in range(4) if j != i]
                per_label.setdefault(k, []).append((vp[i], vp[i] - sum(others) / 3, vp[i] > max(others)))
            if out:
                out.write(json.dumps({"deal": deal, "seats": seats, "vp": vp}) + "\n")
                out.flush()
            if a.record:
                with open(a.record, "a") as rec:
                    rec.write(json.dumps({"deal": deal, "seats": seats, "vp": vp,
                                          "actions": ours(cmd="history")["actions"]}) + "\n")
        el = time.time() - t0
        print(f"deal {d + 1}/{a.deals}  games {stats['games']}  aborted {stats['aborted']}  {el:.0f}s", file=sys.stderr)
    print(json.dumps({"games": stats["games"], "aborted": stats["aborted"], "moves_ours": stats["moves_ours"],
                      "moves_theirs": stats["moves_theirs"]}))
    for k, rows in per_label.items():
        n = len(rows)
        vp = sum(r[0] for r in rows) / n
        m = sum(r[1] for r in rows) / n
        w = sum(r[2] for r in rows) / n
        print(f"{k:40s} seat-games {n:4d}  mean VP {vp:6.1f}  margin {m:+6.1f}  sole wins {w:.0%}")


if __name__ == "__main__":
    main()
