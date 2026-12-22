#!/usr/bin/env python3
# Copied verbatim from mtg/tools/option_audit.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""How often is a player not offered every legal choice, or offered choices our
play net can't tell apart?

usage: python3.12 mtg/tools/option_audit.py --out DIR [--rooms 50] [--chunk 5]
              [--threads 6] [--agents 'heuristic*8'] [--tag NAME] FORMAT...
       python3.12 mtg/tools/option_audit.py --out DIR --table [NAME...]
       python3.12 mtg/tools/option_audit.py --out DIR --files TRACE.jsonl --tag NAME

Every agent except phase's own AI chooses from the list that phase's
`candidate_actions` makes (phase crates/engine/src/ai_support/candidates.rs).
That list is complete for most decisions and a sample for some. This plays
rooms with `mtg run --trace`, which records the list at every decision, works
out how many different answers the rules allow, and counts:

  cut      the list holds fewer answers than the rules allow
  blind    two different answers look the same to the play net (play.rs,
           `action_features` and `semantic`), apart from their place in the
           list and the heuristic's score
  outside  phase's own AI (`phase:hard:play=1:hdraft`) chose an attack or a set
           of blocks that is not in the list, so our agents could not have
  score    combat declared here against the heuristic's score of each creature
           alone (heuristic.rs, `attack` and `block`), which our nets get as an
           input for every option: does it point the other way?

A traced room takes about 10 MB, so rooms are played --chunk at a time and the
trace is deleted after counting. DIR/NAME.games.jsonl gets one line per game;
the same command goes on after a stop. DIR/NAME.json is the summary.

Bounds: hand, library and graveyard cards have no names in a trace, so two
copies of one card count as two answers. Combat ignores rules such as "attacks
if able". A pool of 12 or more cards counts as cut, since the list only looks
at the first 12 (SELECTION_POOL_CAP).
"""
import argparse
import collections
import itertools
import json
import math
import os
import signal
import subprocess
import sys
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[2]
POOL_CAP = 12
BASICS = ("Plains", "Island", "Swamp", "Mountain", "Forest")
# Decisions answered with a set of cards, listed by bounded_select_card_candidates.
SETS = {"DigChoice", "DiscardChoice", "DiscardToHandSize", "ConniveDiscard", "PayCost", "EffectZoneChoice", "MultiTargetSelection",
        "ChooseFromZoneChoice", "HeroEventChoice", "RevealChoice", "DrawnThisTurnTopdeckChoice", "ChooseObjectsSelection", "SearchChoice"}
# Decisions where the list is a single prepared answer.
ONE_ANSWER = {"AssignBlockerDamage", "ChooseUntapSubset", "LibraryTopArrangement", "DigRestSplitChoice"}
# Actions about one card that the net sees without the card (no name, no features).
NO_CARD = {"TurnFaceUp", "UnlockRoomDoor", "CrewVehicle", "SaddleMount", "ActivateStation", "Equip", "Foretell", "CastSpellForFree", "CastPreparedCopy",
           "ActivateNinjutsu", "CastSpellAsSneak", "CastSpellAsWebSlinging", "ChooseLegend", "ChooseUntap", "HarmonizeTap"}
# Answers the net knows only by their place in the list, which is the same every time.
BY_PLACE = {"SelectModes", "ChooseBranch", "ChooseX", "OrderTriggers", "ChooseModalFace", "ChooseAlternativeCast", "ChoosePile", "SubmitPilePartition",
            "DecideOptionalEffect", "DecideOptionalCost", "ChooseTopOrBottom", "ChooseOption", "ChooseManaColor", "PayUnlessCost",
            "ChooseResolutionOptionalPaymentBranch", "ChooseCastingVariant", "ChooseReplacement"}


def fields(option: str) -> tuple[str, list[tuple[str, str]]]:
    """'SelectCards: cards=4, cards=8' -> ('SelectCards', [('cards','4'), ('cards','8')])."""
    kind, _, rest = option.partition(": ")
    out = []
    for part in rest.split(", ") if rest else []:
        k, eq, v = part.partition("=")
        out.append((k, v) if eq else ("", part))
    return kind, out


def values(option: str, key: str) -> list[str]:
    return [v for k, v in fields(option)[1] if k == key]


def block_pairs(option: str) -> list[tuple[str, str]]:
    a = values(option, "assignments")
    return list(zip(a[::2], a[1::2]))


def legal_blocks(pairs_by_option: list) -> int:
    """Number of block declarations: each blocker blocks nothing or one of the
    attackers it may block; an attacker never offered alone needs two."""
    targets = collections.defaultdict(set)
    alone = set()
    for pairs in pairs_by_option:
        for b, a in pairs:
            targets[b].add(a)
        if len(pairs) == 1:
            alone.add(pairs[0][1])
    menace = {a for t in targets.values() for a in t} - alone
    total = math.prod(1 + len(t) for t in targets.values())
    if not menace or total > 100_000:
        return total
    n = 0
    for pick in itertools.product(*[[None, *sorted(t)] for t in targets.values()]):
        c = collections.Counter(pick)
        n += all(c[a] != 1 for a in menace)
    return n


def judge(kind: str, waiting: str, options: list[str]) -> tuple[int, int] | None:
    """(answers offered, answers the rules allow), or None where the list is
    known to be complete. The order of cards is left out (see `ordered`)."""
    real = [o for o in options if not o.startswith("CancelCast")]
    if kind == "DeclareAttackers":
        t = collections.Counter(v[0] for v in (values(o, "attacks") for o in real) if len(v) == 1)
        return len(real), math.prod(1 + k for k in t.values())
    if kind == "DeclareBlockers":
        return len(real), legal_blocks([block_pairs(o) for o in real])
    if kind in ("ScryChoice", "SurveilChoice"):
        c = max(len(values(o, "cards")) for o in real)
        return len(real), 2 ** c
    if kind in SETS:
        sel = [values(o, "cards") or values(o, "Object") for o in real if o.startswith(("SelectCards", "SelectTargets"))]
        if not sel:
            return None
        ids, sizes = {i for s in sel for i in s}, {len(s) for s in sel}
        if kind == "RevealChoice" and len(ids) > 2 and sizes == {0, 1, len(ids)}:
            sizes = set(range(len(ids) + 1))  # "any number": none, all, each single card
        full = sum(math.comb(len(ids), k) for k in sizes)
        if len(sel) in (64, 100, 128):  # stopped at a cap
            full = max(full, len(sel) + 1)
        if kind == "SearchChoice" and max(sizes) < 2:
            return None  # single-card searches list the whole pool
        if len(ids) >= POOL_CAP and max(sizes) >= 1:
            full = max(full, len(sel) + 1)
        return len(sel), full
    if kind == "OrderTriggers":
        k = len(values(real[0], "order"))
        return len(real), math.factorial(k)
    if kind == "AssignCombatDamage":
        v = [int(x) for x in values(real[0], "assignments")]
        m, dmg = len(v) // 2, sum(v[1::2]) + sum(int(x) for k in ("trample_damage", "controller_damage") for x in values(real[0], k))
        return len(real), math.comb(dmg + m - 1, m - 1) if m >= 2 else len(real)
    if kind in ("ProliferateChoice", "TimeTravelChoice"):
        e = sum(len(fields(o)[1]) == 1 for o in real)
        return len(real), 2 ** e
    if kind == "SeparatePilesPartition":
        return len(real), 2 ** max(len(values(o, "pile_a")) for o in real)
    if kind == "DistributeAmong":
        amounts = [int(v) for k, v in fields(real[0])[1] if k not in ("Object", "Player") and v.isdigit()]
        m, total = len(amounts), sum(amounts)
        return len(real), math.comb(total - 1, m - 1) if m >= 1 and total >= m else len(real)
    if kind in ONE_ANSWER:
        return len(real), len(real) + 1
    if kind in ("CrewVehicle", "SaddleMount", "CollectEvidenceChoice"):
        return len(real), len(real) + 1  # smallest covers only / at most 16 sets
    return None


def ordered(kind: str, options: list[str]) -> tuple[int, int] | None:
    """The same with the order of the cards kept on top (scry, surveil)."""
    if kind not in ("ScryChoice", "SurveilChoice"):
        return None
    c = max(len(values(o, "cards")) for o in options)
    return len(options), sum(math.perm(c, k) for k in range(c + 1))


def blind(kind: str, options: list[str]) -> list[str]:
    """Which of the net's blind spots this decision has."""
    out = []
    if kind == "DeclareBlockers":
        by = collections.defaultdict(set)
        for o in options:
            p = block_pairs(o)
            if len(p) == 1:
                by[p[0][0]].add(p[0][1])
        if any(len(a) > 1 for a in by.values()):
            out.append("which attacker a creature blocks")
    if kind == "DeclareAttackers":
        whom = collections.defaultdict(set)
        for o in options:
            if len(values(o, "attacks")) == 1:
                whom[values(o, "attacks")[0]].add(o)
        if any(len(w) > 1 for w in whom.values()):
            out.append("whom a creature attacks (player or planeswalker)")
    seen = collections.defaultdict(set)
    ability = collections.defaultdict(set)
    hidden = 0
    for o in options:
        k, f = fields(o)
        if k == "SelectCards":
            c = [v for n, v in f if n == "cards"]
            if len(c) > 1:
                seen[(c[0], len(c))].add(tuple(c))
        elif k == "ActivateAbility":
            name = [v for n, v in f if n == ""]
            ability[name[0] if name else ""].add(tuple(v for n, v in f if n == "ability_index"))
        elif k in NO_CARD:
            hidden += 1
        elif k in BY_PLACE and "by its place only" not in out:
            out.append("by its place only")
    if any(len(s) > 1 for s in seen.values()):
        out.append("the second and later cards of a set")
    if any(len(s) > 1 for s in ability.values()):
        out.append("which ability of a card")
    if hidden:
        out.append("an action without its card")
    return out


def lands_choice(t: dict, seat: int, chosen: str, mv: dict) -> str | None:
    """A cast that leaves lands untapped: did the engine pick between land types?"""
    if not chosen.startswith("CastSpell: "):
        return None
    name = chosen[len("CastSpell: "):].split(", ")[0]
    lands = [o["name"] for o in t["battlefield"] if o["controller"] == seat and not o["tapped"] and "Land" in o.get("types", "")]
    if name not in mv or len(lands) <= mv[name]:
        return "all lands used"
    return "engine chose the lands" if len(set(lands)) > 1 else "one land type"


def combat(kind: str, options: list[str], chosen) -> str | None:
    """What kind of attack or block was made where there was more to choose than the list shows."""
    if kind == "DeclareAttackers":
        k = len({v[0] for v in (values(o, "attacks") for o in options) if len(v) == 1})
        if k < 3:
            return None
        n = len(chosen["data"]["attacks"]) if isinstance(chosen, dict) else len(values(options[chosen], "attacks"))
        return "attack, 3+ could: " + ("nobody" if n == 0 else "one" if n == 1 else "all" if n == k else "some")
    pairs = [block_pairs(o) for o in options]
    blockers = {b for p in pairs for b, _ in p}
    if len(blockers) < 2:
        return None
    mine = [(str(b), str(a)) for b, a in chosen["data"]["assignments"]] if isinstance(chosen, dict) else pairs[chosen]
    most = max(collections.Counter(a for _, a in mine).values(), default=0)
    return "block, 2+ could: " + ("nobody" if not mine else "one blocker" if len(mine) == 1 else "several, one each" if most == 1 else "two or more on one attacker")


def against_score(kind: str, t: dict, seat: int, chosen, mv: dict) -> list[str]:
    """Counters for one declaration: the creatures that attack or block here,
    and the heuristic's score for each of them alone."""
    creatures = {str(o["id"]): (*o["pt"], mv.get(o["name"], 0), o) for o in t["battlefield"] if o.get("pt") and "Creature" in o.get("types", "")}
    opts = t["options"]
    out = []
    if kind == "DeclareAttackers":
        could = {v[0] for v in (values(o, "attacks") for o in opts) if len(v) == 1} & set(creatures)
        if len(could) < 2:
            return out
        went = {str(i) for i, _ in chosen["data"]["attacks"]} if isinstance(chosen, dict) else set(values(opts[chosen], "attacks"))
        block = [(p, q) for p, q, _, o in creatures.values() if o["controller"] != seat and not o["tapped"]]

        def score(i):
            p, q = creatures[i][:2]
            if not block:
                return p + 0.5
            dies, kills = any(bp >= q for bp, _ in block), all(p >= bt for _, bt in block)
            return 0.8 * p if not dies else 0.3 * p if kills else -1.0

        likes = {i for i in could if score(i) > 0}
        out.append("attack, 2+ could")
        if likes != went & could:
            out.append("attack, 2+ could: another set than the score's")
        for i in could:
            out.append("creature that could attack")
            if (i in likes) != (i in went):
                out.append("creature that could attack: " + ("attacks, the score is against it" if i in went else "stays home, the score is for attacking"))
        return out
    mine = [(str(b), str(a)) for b, a in chosen["data"]["assignments"]] if isinstance(chosen, dict) else block_pairs(opts[chosen])
    incoming = sum(max(p, 0) for p, _, _, o in creatures.values() if o["controller"] != seat and o["tapped"])
    life = t["players"][seat]["life"]
    groups = collections.defaultdict(list)
    for b, a in mine:
        if b in creatures and a in creatures:
            (bp, bt, bm, _), (ap, at, am, _) = creatures[b], creatures[a]
            groups[a].append((3.0 if bp >= at else 1.0) if bt > ap else 0.5 * ap + 0.3 * (am - bm) if bp >= at else 2.0 if life <= incoming else -2.0)
    for v in groups.values():
        k = "one blocker on an attacker" if len(v) == 1 else "two or more blockers on an attacker"
        out.append(k)
        if min(v) <= 0:
            out.append(k + (": the score is against it" if len(v) == 1 else ": the score is against at least one"))
        if len(v) > 1 and max(v) <= 0:
            out.append(k + ": the score is against each")
    return out


def count_game(g: dict, mv: dict) -> dict:
    d, cut, order, blinds, size, casts, fight, outside, score = (collections.Counter() for _ in range(9))
    alone, last = 0, None
    for x in g["decisions"]:
        t = x["t"]
        kind = t["waiting"].split(" ")[0].split("(")[0]
        opts = t["options"]
        d[kind] += 1
        alone += len(opts) == 1
        if sum(len(values(o, "cards")) != 1 and not o.startswith(("CastSpell", "PlayLand", "ActivateAbility", "ChooseTarget")) for o in opts) > 63:
            size["more unnamed options than places"] += 1
        if kind == "TargetSelection" and last == (kind, x["p"]):
            size["later target of one spell"] += 1
        last = (kind, x["p"])
        if isinstance(x["c"], dict):
            outside[kind] += 1
        if kind in ("DeclareAttackers", "DeclareBlockers") and opts:
            c = combat(kind, opts, x["c"])
            if c:
                fight[c] += 1
            score.update(against_score(kind, t, x["p"], x["c"], mv))
        j = judge(kind, t["waiting"], opts) if opts else None
        if j and j[1] > j[0]:
            cut[kind] += 1
            size[f"{kind} {j[0]}/{min(j[1], 10**6)}"] += 1
        j = ordered(kind, opts) if opts else None
        if j and j[1] > j[0]:
            order[kind] += 1
        for b in blind(kind, opts):
            blinds[b] += 1
        if kind == "Priority" and x["c"] is not None and isinstance(x["c"], int):
            c = lands_choice(t, x["p"], opts[x["c"]], mv)
            if c:
                casts[c] += 1
    return {"decisions": dict(d), "one_option": alone, "cut": dict(cut), "order": dict(order), "blind": dict(blinds), "size": dict(size), "casts": dict(casts),
            "fight": dict(fight), "outside": dict(outside), "score": dict(score), "end": g["end"]["kind"], "turns": g["turns"]}


def summary(f: Path) -> dict:
    games = [json.loads(line) for line in f.read_text().splitlines()]
    n = len(games)

    def rate(part, key):
        x = np.array([g.get(part, {}).get(key, 0) for g in games], float)
        return {"per_100_games": round(float(100 * x.mean()), 1), "ci95": round(float(196 * x.std(ddof=1) / n ** 0.5), 1), "games_with": round(float((x > 0).mean()), 4)}

    kinds = sorted({k for g in games for k in g["decisions"]}, key=lambda k: -sum(g["decisions"].get(k, 0) for g in games))
    out = {"games": n, "one_option": round(float(np.mean([g["one_option"] for g in games])), 1),
           "decisions_per_game": round(float(np.mean([sum(g["decisions"].values()) for g in games])), 1), "kinds": {}}
    for k in kinds:
        r = {"seen": rate("decisions", k)}
        for part in ("cut", "order"):
            if any(k in g[part] for g in games):
                r[part] = rate(part, k)
        sizes = collections.Counter()
        for g in games:
            for s, c in g["size"].items():
                if s.startswith(k + " "):
                    sizes[s.split(" ")[1]] += c
        if sizes:
            legal = np.repeat([int(s.split("/")[1]) for s in sizes], list(sizes.values()))
            offered = np.repeat([int(s.split("/")[0]) for s in sizes], list(sizes.values()))
            r["when_cut"] = {"offered_median": float(np.median(offered)), "legal_median": float(np.median(legal)), "legal_90": float(np.quantile(legal, 0.9))}
        out["kinds"][k] = r
    for part in ("blind", "casts", "fight", "outside", "score"):
        out[part] = {b: rate(part, b) for b in sorted({k for g in games for k in g.get(part, {})})}
    for b in ("more unnamed options than places", "later target of one spell"):
        out[b] = rate("size", b)
    return out


def show(name: str, s: dict):
    print(f"\n{name}: {s['games']} games, {s['decisions_per_game']} decisions per game, {s['one_option']} of them with one option")
    print("| Decision | seen per 100 games | list cut per 100 games | games with a cut list | offered / legal when cut (median) |\n|---|---|---|---|---|")
    for k, r in s["kinds"].items():
        for part, label in (("cut", k), ("order", k + ", order of the kept cards")):
            if part in r:
                c, w = r[part], r.get("when_cut") if part == "cut" else None
                print(f"| {label} | {r['seen']['per_100_games']} | {c['per_100_games']} ±{c['ci95']} | {c['games_with']:.1%} | {f'''{w['offered_median']:.0f} / {w['legal_median']:.0f}''' if w else ''} |")
    for part, label in (("blind", "What the net can't see"), ("outside", "Chosen outside the list"), ("fight", "Combat choices"), ("score", "Combat against the heuristic's score"), ("casts", "Lands paying for a cast")):
        if s[part]:
            print(f"| {label} | per 100 games | games with it |\n|---|---|---|")
            for b, r in s[part].items():
                print(f"| {b} | {r['per_100_games']} ±{r['ci95']} | {r['games_with']:.1%} |")
    for b in ("more unnamed options than places", "later target of one spell"):
        print(f"{b}: {s[b]['per_100_games']} ±{s[b]['ci95']} per 100 games, {s[b]['games_with']:.1%} of games")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("formats", nargs="*")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--rooms", type=int, default=50)
    ap.add_argument("--chunk", type=int, default=5)
    ap.add_argument("--threads", default="6")
    ap.add_argument("--seed", type=int, default=5000)
    ap.add_argument("--agents", default="heuristic*8")
    ap.add_argument("--tag", default="")
    ap.add_argument("--files", nargs="*", type=Path, default=[])
    ap.add_argument("--mana", type=Path, help="JSON {card name: mana value}")
    ap.add_argument("--table", action="store_true")
    ap.add_argument("--bin", default=str(REPO / "mtg/data.nosync/heur-lab/bin/mtg8"))
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    if a.table:
        for f in sorted(a.out.glob("*.games.jsonl")):
            name = f.name[:-len(".games.jsonl")]
            if not a.formats or name in a.formats:
                s = summary(f)
                (a.out / f"{name}.json").write_text(json.dumps(s, indent=1))
                show(name, s)
        return
    mv = json.loads(a.mana.read_text()) if a.mana else {}
    child, stopping = None, False

    def stop(*_):
        nonlocal stopping
        stopping = True
        if child:
            child.terminate()
        else:
            sys.exit(130)

    signal.signal(signal.SIGTERM, stop)
    signal.signal(signal.SIGINT, stop)

    def add(trace: Path, games: Path):
        lines = []
        with open(trace) as h:
            for line in h:
                r = json.loads(line)
                lines += [json.dumps(count_game(g, mv)) for m in r["matches"] for g in m["games"]]
        with open(games, "a") as h:
            h.write("\n".join(lines) + "\n")

    if a.files:
        g = a.out / f"{a.tag}.games.jsonl"
        for f in a.files:
            add(f, g)
        show(a.tag, summary(g))
        return
    for fmt in a.formats:
        name = "".join(c if c.isalnum() else "-" for c in fmt) + (f"-{a.tag}" if a.tag else "")
        games, done = a.out / f"{name}.games.jsonl", a.out / f"{name}.chunks"
        k0 = int(done.read_text()) if done.exists() else 0
        for k in range(k0, math.ceil(a.rooms / a.chunk)):
            trace = a.out / f"{name}.trace.tmp"
            trace.unlink(missing_ok=True)
            child = subprocess.Popen([a.bin, "run", "--format", fmt, "--agents", a.agents, "--rooms", str(a.chunk), "--seed", str(a.seed + 1000 * k),
                                      "--threads", str(a.threads), "--trace", "--out", str(trace)], env={**os.environ, "MTG_FORMAT": fmt},
                                     stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
            err = child.communicate()[1]
            rc, child = child.returncode, None
            if stopping:
                trace.unlink(missing_ok=True)
                sys.exit(130)
            if rc:
                sys.exit(f"{fmt}: {err[-500:]}")
            add(trace, games)
            trace.unlink()
            done.write_text(str(k + 1))
        s = summary(games)
        (a.out / f"{name}.json").write_text(json.dumps(s, indent=1))
        show(name, s)
        sys.stdout.flush()


if __name__ == "__main__":
    main()
