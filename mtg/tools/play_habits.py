#!/usr/bin/env python3
"""How a net plays: obvious mistakes, instants, attacks and blocks, for the holiday report page.

usage: python3.12 mtg/tools/play_habits.py NET.safetensors --name hol-NN     # about 2 minutes
       python3.12 mtg/tools/play_habits.py --baseline                        # the players a net is compared with

The player meets phase's AI in 400 recorded games: human FDN decks, and the same deals for every player. They are played in
phase for every net, also one that trained on Antikythera (aky-play), because phase's AI and the auditor's notes exist only
there and the rows of the tables must stay comparable. The net reads and answers the same in both. The games are
read once and deleted. A net trained on the rules floor always plays with it, so facts the floor enforces show as zero.

Obvious mistakes are the notes of the floor's auditor (mtg/ai/src/floor.rs), counted once a turn and per 100 games.
Checked by playing both choices out in experiments/2026-12-22-floor-overrule-playouts: no advice there hurts. On top:
- win:     it could win and didn't. Not counted if it won that turn anyway.
- death:   it could have stayed alive. Counted only if it lost that turn or the next.
- land:    the turn ended without a land although one could be played. The auditor's own note also fires when a spell
           comes first and the land after it, so it isn't used.
- wasted:  a spell or ability that did nothing, or left it worse off than passing. Triggers are left out: they aren't its choice.
           So is "worse off" for planeswalkers, because the auditor doesn't count loyalty.

Writes to holiday/report: mistakes.json, instants.json, combat.json (a row per player: the last six cycles, then the
players to compare with) and examples.json (some mistakes of the newest net). Everything is kept in holiday/habits.json.
"""
import argparse
import collections
import json
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from floor_metrics import CARDS, cast_name

MTG = Path(__file__).resolve().parents[1]
HOLIDAY = MTG / "data.nosync/holiday"
OLD_NET = MTG / "data.nosync/runs/play-steps/nets/i00080.safetensors"
DECKS = HOLIDAY / "habit-decks.jsonl"
NOTES = {"lethal_attack": "win", "wins_now": "win", "survive": "death", "loses_now": "death", "swing_back": "counter", "does_nothing": "wasted",
         "harmful": "wasted", "unused_mana": "mana", "idle_step": "early", "land_colour": "colour", "mulligan": "hand", "keep": "hand"}
MISTAKES = ["win", "death", "counter", "wasted", "land", "colour", "mana", "early", "hand"]


def write(p: Path, rows):
    tmp = p.with_name(f".{p.name}.tmp")
    tmp.write_text(json.dumps(rows, indent=1, allow_nan=False))
    os.replace(tmp, p)


def instant_cards() -> tuple:
    """(instants, creatures and other cards with flash), lower-case names."""
    inst, flash = set(), set()
    for k, c in json.loads(CARDS.read_text(encoding="utf-8")).items():
        if "Instant" in c["card_type"]["core_types"]:
            inst.add(k)
        elif "Flash" in (c.get("keywords") or []):
            flash.add(k)
    return inst, flash


def option(d) -> str:
    c, o = d["c"], d["t"]["options"]
    return o[c] if isinstance(c, int) and c < len(o) else json.dumps(c)


def attackers(o: str) -> int:
    if o.startswith("{"):
        return len((json.loads(o).get("data") or {}).get("attacks", []))
    return o.count("attacks=")


def creatures(t, p):
    return {o["id"] for o in t["battlefield"] if o["controller"] == p and o.get("pt")}


def walker(t, name) -> bool:
    """A planeswalker's ability: the auditor doesn't count loyalty, so it calls raising it a loss."""
    return any(o["name"] == name and "Planeswalker" in o.get("types", "") for o in t["battlefield"])


class Tally:
    def __init__(self, inst, flash):
        self.inst, self.flash = inst, flash
        self.c = collections.Counter()
        self.examples = collections.defaultdict(list)

    def game(self, g):
        """Counts what room seat 0 did in one traced game."""
        c, p = self.c, g["seats"].index(0)
        ds = [d for d in g["decisions"] if d.get("t")]
        last = max((d["t"]["turn"] for d in ds), default=0)
        won, lost = g["winner"] == 0, g["winner"] == 1
        c["games"] += 1
        c["wins"] += won
        c["draws"] += not won and not lost
        c["turns"] += g["turns"]
        source = (None, 0, None)  # what the player last cast or activated: (name, turn, its entry in casts)
        seen, casts, lands, held = set(), [], collections.defaultdict(lambda: [False, False]), collections.defaultdict(lambda: [False, False])

        def mistake(kind, d, card=None, why=None):
            t = d["t"]
            if (kind, t["turn"]) in seen:
                return
            seen.add((kind, t["turn"]))
            c["m_" + kind] += 1
            self.examples[kind].append((d, p, card, why))

        for i, d in enumerate(ds):
            if d["p"] != p:
                continue
            t, o = d["t"], option(d)
            turn, own, phase, wait = t["turn"], t["active"] == p, t["phase"], t["waiting"].split(" ")[0]
            name = cast_name(o)
            if name:
                n = name.lower()
                kind = "instant" if n in self.inst else "flash" if n in self.flash else None
                enemy = any(s.endswith(f"(P{1 - p})") for s in t["stack"])
                when = "answer" if enemy else "theirs" if not own else "main" if "Main" in phase else "combat"
                casts.append([name, kind, when, turn, False])
                source = (name, turn, casts[-1])
            elif o.startswith("ActivateAbility"):
                source = (o.split(", ", 1)[1] if ", " in o else "an ability", turn, None)
            elif o.startswith("CancelCast"):
                if source[2] in casts:
                    casts.remove(source[2])
                source = (None, 0, None)
            if own and "Main" in phase and wait == "Priority":
                lands[turn][0] |= any(x.startswith("PlayLand") for x in t["options"])
                if lands[turn][0]:
                    lands[turn].append(d)
                lands[turn][1] |= o.startswith("PlayLand")
            if not own and wait == "Priority":
                fast = [x for x in map(cast_name, t["options"]) if x and x.lower() in self.inst | self.flash]
                held[turn][0] |= bool(fast)
                held[turn][1] |= bool(name)

            verdict, _, why = (d.get("a") or "").partition(":")
            kind = NOTES.get(why) if verdict in ("missed", "broke", "against") else None
            if kind == "win" and not (won and turn == last):
                mistake("win", d, why=why)
            elif kind == "death" and lost and last - turn <= 1:
                mistake("death", d, why=why)
            elif kind == "wasted" and not wait.startswith("Trigger") and not (why == "harmful" and source[1] == turn and walker(t, source[0])):
                card = source[0] if source[1] == turn else None
                if card and source[2]:
                    source[2][4] = True
                mistake("wasted", d, card, why)
            elif kind and kind not in ("win", "death", "wasted"):
                mistake(kind, d, name or (o.split(", ", 1)[1] if ", " in o and not o.startswith(("Declare", "{")) else None), why)

            if wait == "DeclareAttackers" and d["n"] >= 2:
                k = attackers(o)
                most = max([k, *map(attackers, t["options"])])
                c["attack_chances"] += 1
                c["attack_none" if not k else "attack_all" if k == most else "attack_some"] += 1
                after = next((x["t"] for x in ds[i + 1:] if x["t"]["turn"] != turn or x["t"]["phase"] in ("PostCombatMain", "End", "Cleanup")), None)
                if k and after:
                    c["attacks_seen"] += 1
                    dead = len(creatures(t, p) - creatures(after, p))
                    c["attack_bad"] += bool(dead) and not creatures(t, 1 - p) - creatures(after, 1 - p) and after["players"][1 - p]["life"] >= t["players"][1 - p]["life"]
            if wait == "DeclareBlockers" and d["n"] >= 2:
                c["block_chances"] += 1
                c["blocks"] += "assignments=" in o or '"assignments": [[' in o

        for turn, x in lands.items():
            if x[0] and turn != last:  # the last turn may be cut short
                c["land_turns"] += 1
                if not x[1]:
                    mistake("land", x[-1])
        for can, did in held.values():
            c["held_turns"] += can
            c["held_used"] += can and did
        for _, kind, when, _, wasted in casts:
            if kind:
                c[f"{kind}s"] += 1
                c[f"{kind}_{when}"] += 1
                c[f"{kind}_wasted"] += wasted
        got = collections.Counter(n for n in g["drawn"][p] if n.lower() in self.inst)
        used = collections.Counter(n for n, kind, *_ in casts if kind == "instant")
        c["inst_drawn"] += sum(got.values())
        c["inst_used"] += sum(min(k, used[n]) for n, k in got.items())

    def row(self):
        c, g = self.c, max(self.c["games"], 1)
        share = lambda a, b: round(c[a] / c[b], 4) if c[b] else None
        m = {k: round(100 * c["m_" + k] / g, 1) for k in MISTAKES}
        return {
            "games": c["games"], "win": round((c["wins"] + c["draws"] / 2) / g, 4), "turns": round(c["turns"] / g, 1),
            "mistakes": {"all": round(sum(m.values()), 1), **m},
            "instants": {"per_game": round(c["instants"] / g, 2), "used": share("inst_used", "inst_drawn"), "main": share("instant_main", "instants"), "combat": share("instant_combat", "instants"),
                         "theirs": share("instant_theirs", "instants"), "answer": share("instant_answer", "instants"), "wasted": share("instant_wasted", "instants"),
                         "held": share("held_used", "held_turns"), "flash": c["flashs"],
                         "flash_theirs": round((c["flash_theirs"] + c["flash_answer"]) / c["flashs"], 4) if c["flashs"] else None},
            "combat": {"none": share("attack_none", "attack_chances"), "some": share("attack_some", "attack_chances"), "all": share("attack_all", "attack_chances"),
                       "bad": share("attack_bad", "attacks_seen"), "blocks": share("blocks", "block_chances")},
        }

    def said(self) -> list:
        """Up to two examples of each kind of mistake, in words, the costly kinds first."""
        out = []
        for kind in MISTAKES:
            for d, p, card, why in self.examples[kind][:2]:
                t, o = d["t"], option(d)
                me, you = t["players"][p]["life"], t["players"][1 - p]["life"]
                k = attackers(o)
                did = f"attacked with {k} creature{'s' * (k != 1)}" if k else "attacked with nothing" if "DeclareAttackers" in o else f"cast {cast_name(o)}" if cast_name(o) else "passed" if o.startswith("Pass") else "did something else"
                m = re.fullmatch(r"ChooseTarget: Object=(\d+)", o)
                own = next((x["name"] for x in t["battlefield"] if m and x["id"] == int(m[1]) and x["controller"] == p), None)
                aim = f" on its own {own}" if own else ""
                out.append({"kind": kind, "says": f"Turn {t['turn']}, at {me} life against {you}: " + {
                    "win": f"it could have won but {did}.",
                    "death": f"it {'blocked badly' if 'Block' in o else did} and lost, though another choice kept it alive.",
                    "counter": f"it {did} and left itself open to a deadly counter-attack.",
                    "wasted": f"it used {card or 'a card'}{aim}, which {'did nothing' if why == 'does_nothing' else 'looked worse than doing nothing'}.",
                    "land": "it ended its turn with a land it could have played.",
                    "colour": f"it played {card or 'a land'} although another land would have let it cast more.",
                    "mana": "it passed with enough mana to cast something from its hand.",
                    "early": f"it used {card or 'something'} in its {t['phase'].lower()} step, where waiting costs nothing.",
                    "hand": f"it {'kept' if 'Keep' in o else 'sent back'} an opening hand of {len(t['players'][p]['hand'])} cards with {(n := sum(1 for c in t['players'][p]['hand'] if c in LANDS))} land{'s' * (n != 1)}."}[kind]})
        return out


LANDS: set = set()


def measure(agent: str, games: int, threads: int, exe: Path) -> Tally:
    if not DECKS.exists():  # every tenth of the first 4,000 human decks: small, and the same for every player
        with (MTG / "data.nosync/human/fdn-decks.jsonl").open() as f:
            decks = [l for i, l in zip(range(4000), f) if i % 10 == 9]
        DECKS.write_text("".join(decks))
    LANDS.update(c["name"] for c in json.loads(CARDS.read_text(encoding="utf-8")).values() if "Land" in c["card_type"]["core_types"])
    raw = HOLIDAY / f".habits-{os.getpid()}.jsonl"
    try:
        r = subprocess.run(["nice", "-n", "10", exe, "games", "--format", "set:FDN", "--a", agent, "--b", "phase:hard", "--decks-a", DECKS, "--games", str(games),
                            "--threads", str(threads), "--seed", "20261224", "--trace", "--out", raw], cwd=MTG, capture_output=True, text=True, timeout=1800,
                           env={**os.environ, "MTG_FORMAT": "set:FDN", "MTG_FLOOR_QUICK": "0"})
        if r.returncode or "bad agent" in r.stderr:
            sys.exit(f"the games failed: {r.stderr[-600:]}")
        t = Tally(*instant_cards())
        with raw.open() as f:
            for line in f:
                for m in json.loads(line)["matches"]:
                    for g in m["games"]:
                        t.game(g)
    finally:
        raw.unlink(missing_ok=True)
    if t.c["games"] != games:
        sys.exit(f"only {t.c['games']} of {games} games came back")
    return t


def publish(all_: dict, out: Path):
    cycles = [n for n, r in all_.items() if r["kind"] == "cycle"][::-1][:6]
    names = cycles + [n for n, r in all_.items() if r["kind"] == "baseline"]
    for part in ("mistakes", "instants", "combat"):
        write(out / f"{part}.json", [{"player": n, "kind": all_[n]["kind"], **all_[n][part]} for n in names])
    if names:
        write(out / "examples.json", [{"player": names[0], **x} for x in all_[names[0]]["examples"]])


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("net", nargs="?", type=Path)
    ap.add_argument("--name")
    ap.add_argument("--baseline", action="store_true")
    ap.add_argument("--games", type=int, default=400)
    ap.add_argument("--threads", type=int, default=5)
    ap.add_argument("--exe", type=Path, default=MTG / "target.nosync/release/mtg")
    ap.add_argument("--dir", type=Path, default=HOLIDAY, help="where habits.json and report/ are")
    a = ap.parse_args()
    if a.baseline:
        agents = {"The old net, with the rules": f"net:play={OLD_NET}+floor", "The old net, without the rules": f"net:play={OLD_NET}", "The rules alone": "floor", "Phase's AI": "phase:hard"}
    elif a.net and a.net.exists() and a.name:
        agents = {a.name: f"net:play={a.net.resolve()}+floor"}
    else:
        sys.exit("wants --baseline, or an existing NET.safetensors and --name")
    for name, agent in agents.items():
        t = measure(agent, a.games, a.threads, a.exe.resolve())
        p = a.dir / "habits.json"
        all_ = json.loads(p.read_text()) if p.exists() else {}
        all_[name] = {"kind": "baseline" if a.baseline else "cycle", **t.row(), "examples": t.said()}
        write(p, all_)  # after each player, so an interruption keeps the ones that are done
        (a.dir / "report").mkdir(exist_ok=True)
        publish(all_, a.dir / "report")
        print(name, json.dumps({k: v for k, v in all_[name].items() if k != "examples"}), flush=True)


if __name__ == "__main__":
    main()
