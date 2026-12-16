#!/usr/bin/env python3
"""Seat bmboucher/wingspan's agent inside our engine (src/bin/xarena.rs).

Run by xarena with the outside project's own Python (its venv has the
``wingspan`` package, torch and the bundled model). One JSON line in, one out:

    {"op": "hello"}                          -> {"ok": true, ...}
    {"op": "decide", "seat": s, "state": {...}, "legal": [...]}
                                             -> {"plan": [tokens], "why": str}

How a decision is answered: the state our engine exported is rebuilt as their
``GameState``, and *their own engine code* runs from the point that matches our
top frame (a turn start runs their whole turn; a lay-eggs frame their egg
loop; a brown-power offer their row activation from that bird; ...), with
their agent deciding. The run stops at the first chance event (deck draw,
tray refill, dice roll: we cannot know the outcome, our engine owns it) or at
the first decision of another seat. The choices made until then become plan
tokens (see ``wingspan::xbridge::match_token``), matched against our legal
steps. So their net sees the decision menus their own engine would show it.

Hidden information: opponents' private hand cards and bonus cards are
resampled from the unseen cards before their engine sees the state.
"""
from __future__ import annotations

import argparse
import json
import random
import re
import sys
import traceback

import torch

from wingspan import agents, cards, decisions, release, state
from wingspan.engine import actions, core, helpers
from wingspan.engine import powers as powers_pkg
from wingspan.players import loaders
from wingspan.training import policy

BIRDS, BONUSES, GOALS = cards.load_all()
BIRD = {b.id: b for b in BIRDS}
BONUS = {b.name: b for b in BONUSES}
# Our name -> theirs, where the two card lists differ.
BONUS_ALIAS = {"Omnivore Expert": "Omnivore Specialist"}
for _ours, _theirs in BONUS_ALIAS.items():
    BONUS[_ours] = BONUS[_theirs]
BONUS_OURS = {v: k for k, v in BONUS_ALIAS.items()}
GOAL = {g.category: g for g in GOALS}
HAB = {"forest": cards.Habitat.FOREST, "grassland": cards.Habitat.GRASSLAND, "wetland": cards.Habitat.WETLAND}
HAB_IDX = [cards.Habitat.FOREST, cards.Habitat.GRASSLAND, cards.Habitat.WETLAND]
FOODS = list(cards.ALL_FOODS)  # invertebrate, seed, fish, fruit, rodent: our order too


class StopSim(Exception):
    """Their engine reached something we must not simulate."""


class NoRandom(random.Random):
    """Any use of randomness is a chance event: stop."""

    def random(self) -> float:  # noqa: D401
        raise StopSim("rng")

    def getrandbits(self, k: int) -> int:
        raise StopSim("rng")


class SimState(state.GameState):
    """Their state, with every deck draw a stop."""

    def draw_bird(self, *, revealed_to: int | None = None):  # type: ignore[override]
        raise StopSim("draw bird")

    def draw_bonus(self, *, revealed_to: int | None = None):  # type: ignore[override]
        raise StopSim("draw bonus")

    def refill_tray(self):  # type: ignore[override]
        if any(b is None for b in self.tray):
            raise StopSim("refill tray")
        return []

    def reset_tray(self):  # type: ignore[override]
        raise StopSim("reset tray")


# ---------------------------------------------------------------------------
# State conversion

_GOAL_RE = re.compile(r"^(\w+)(?:\((\w+)\))?$")


def goal_of(debug: str) -> cards.EndRoundGoal:
    m = _GOAL_RE.match(debug)
    if not m:
        raise ValueError(f"goal {debug!r}")
    kind, arg = m.group(1), (m.group(2) or "").lower()
    cat = {
        "BirdsIn": f"birds_{arg}",
        "EggsIn": f"eggs_{arg}",
        "EggsInNest": f"eggs_{arg}",
        "NestBirdsWithEgg": f"{arg}_birds_with_eggs",
        "EggSets": "egg_sets_3habitats",
        "TotalBirds": "total_birds",
    }.get(kind)
    if cat is None or cat not in GOAL:
        raise ValueError(f"goal {debug!r} has no core equivalent")
    return GOAL[cat]


def build(st: dict, seat: int, rng: random.Random) -> SimState:
    n = st["n"]
    rnd = min(st["round"], 3)
    # Unseen by `seat`: the deck and the other seats' private hand cards.
    unseen = list(st["deck"])
    for q in range(n):
        if q != seat:
            pub = set(st["players"][q]["hand_public"])
            unseen += [w for w in st["players"][q]["hand"] if w not in pub]
    rng.shuffle(unseen)
    unseen_bonus = [b for b in st["bonus_deck"]]
    for q in range(n):
        if q != seat:
            unseen_bonus += st["players"][q]["bonus"]
    rng.shuffle(unseen_bonus)

    players = []
    for q in range(n):
        P = st["players"][q]
        pl = state.Player(id=q, name=f"P{q}")
        if q == seat:
            hand = [BIRD[w] for w in P["hand"]]
            bonus = [BONUS[b] for b in P["bonus"]]
        else:
            pub = set(P["hand_public"])
            hidden = [w for w in P["hand"] if w not in pub]
            hand = [BIRD[w] for w in P["hand"] if w in pub] + [BIRD[unseen.pop()] for _ in hidden]
            bonus = [BONUS[unseen_bonus.pop()] for _ in P["bonus"]]
        pl.hand = hand
        pl.known_hand = [BIRD[w] for w in P["hand_public"]]
        pl.bonus_cards = bonus
        pl.food = state.FoodPool(counts=[P["food"][i] - P["setup_food"][i] for i in range(5)])
        for h, row in enumerate(P["rows"]):
            habitat = HAB_IDX[h]
            for c, sl in enumerate(row):
                pb = state.PlayedBird(
                    bird=BIRD[sl["bird"]],
                    eggs=sl["eggs"],
                    cached_food=state.FoodPool(counts=list(sl["cached"])),
                    tucked_cards=sl["tucked"],
                    pink_fired=bool(P["pink_spent"] >> (h * 5 + c) & 1),
                )
                pl.board[habitat].append(pb)
        pl.action_cubes_left = P["cubes"]
        pl.round_goal_points = sum(P["goal_points"])
        players.append(pl)

    feeder = st["feeder"]
    bf = state.Birdfeeder(counts=state.FoodPool(counts=list(feeder[:5])), choice_dice=feeder[5])
    goals = [goal_of(g) for g in st["goals"]]
    turns_before = sum(n * state.ROUND_CUBES[r] for r in range(rnd))
    gs = SimState(
        rng=NoRandom(),
        players=players,
        current_player=st["active"],
        start_player=(st["first"] - rnd) % n,
        round_idx=rnd,
        turn_counter=turns_before + st["turns_this_round"],
        bird_deck=[BIRD[w] for w in unseen],
        bird_discard=[BIRD[w] for w in st["discard"]],
        bonus_deck=[BONUS[b] for b in unseen_bonus],
        bonus_discard=[BONUS[b] for b in st["bonus_discard"]],
        tray=[BIRD[w] if w is not None else None for w in st["tray"]],
        birdfeeder=bf,
        round_goals=goals,
        turn_end_discards=st["eot_discards"],
    )
    # Scored rounds: VP as awarded; counts from the boards now (our engine
    # does not keep the counts at scoring time; only the encoder reads them).
    from wingspan.engine import scoring

    for r in range(st["round"] if st["round"] <= 4 else 4):
        if r >= 4:
            break
        counts = [scoring.eval_goal(pl, goals[r]) for pl in players]
        gs.scored_goals.append(
            state.RoundGoalResult(counts=counts, vp_awarded=[st["players"][q]["goal_points"][r] for q in range(n)])
        )
    return gs


# ---------------------------------------------------------------------------
# Recording their decisions


class Recorder:
    def __init__(self, seat: int, agent):
        self.seat = seat
        self.agent = agent
        self.log: list = []  # (decision, choice) or ("power", bird_id)

    def __call__(self, eng, decision):
        if decision.player_id != self.seat:
            raise StopSim("another seat decides")
        ch = self.agent(eng, decision)
        self.log.append((decision, ch))
        return ch


_ACTIVE: list[Recorder] = []
_orig_dispatch = powers_pkg.dispatch_power


def _dispatch_marked(engine, agent, player, pb, habitat, trigger):
    if _ACTIVE and player.id == _ACTIVE[-1].seat:
        _ACTIVE[-1].log.append(("power", pb.bird.id))
    return _orig_dispatch(engine, agent, player, pb, habitat, trigger)


powers_pkg.dispatch_power = _dispatch_marked

_orig_ask = core.Engine.ask


def _ask_recorded(self, agent, decision):
    """Forced (single-choice) decisions never reach the agent: record them too,
    since our engine may still ask them."""
    ch = _orig_ask(self, agent, decision)
    if _ACTIVE and len(decision.choices) == 1 and decision.player_id == _ACTIVE[-1].seat:
        _ACTIVE[-1].log.append((decision, ch))
    return ch


core.Engine.ask = _ask_recorded


def slot_tok(player: state.Player, pb: state.PlayedBird) -> str | None:
    for habitat, row in player.board.items():
        for c, x in enumerate(row):
            if x is pb:
                return f"slot:{habitat.value}:{c}"
    return None


def _sort_key(tok: str):
    parts = tok.split(":")
    if parts[0] == "slot":
        return (HAB_IDX.index(HAB[parts[1]]), int(parts[2]))
    if parts[0] == "card":
        return (WS_TO_OUR.get(int(parts[1]), 0),)
    return (0,)


# Decisions whose consecutive runs commute: our engine takes them in a
# canonical order (slot index, card id), theirs in the agent's.
_RUNS = (decisions.LayEggDecision, decisions.RemoveEggDecision)


def tokens(log: list, gs: SimState) -> list[str]:
    out: list[str] = []
    run_cls = None
    run_start = 0
    i = 0
    while i < len(log):
        item = log[i]
        if item[0] == "power":
            # The first ask inside the power, if it is a take-it-or-leave-it
            # gate, is the activation choice itself.
            nxt = log[i + 1] if i + 1 < len(log) else None
            if nxt and nxt[0] != "power" and isinstance(nxt[0], (decisions.AcceptExchangeDecision, decisions.ActivateTuckDecision)):
                _sort_run(out, run_start)
                run_cls, run_start = None, len(out) + 1
                out.append(f"power:{item[1]}:{'no' if isinstance(nxt[1], decisions.SkipChoice) else 'yes'}")
                i += 2
                continue
            _sort_run(out, run_start)
            run_cls, run_start = None, len(out) + 1
            out.append(f"power:{item[1]}:yes")
            i += 1
            continue
        d, ch = item
        toks = choice_tokens(d, ch, gs)
        cls = type(d)
        tray_pick = isinstance(d, decisions.DrawCardsPickSourceDecision) and toks and toks[0].startswith("card:")
        key = cls if (isinstance(d, _RUNS) or tray_pick) and toks and toks[0] != "skip" else None
        if key is None or key != run_cls:
            _sort_run(out, run_start)
            run_cls, run_start = key, len(out)
        out += toks
        if key is None:
            run_start = len(out)
        i += 1
    _sort_run(out, run_start)
    return out


def _sort_run(out: list[str], start: int) -> None:
    if len(out) - start > 1:
        out[start:] = sorted(out[start:], key=_sort_key)


def choice_tokens(d, ch, gs) -> list[str]:
    if isinstance(ch, decisions.SkipChoice):
        return ["skip"]
    if isinstance(ch, decisions.MainActionChoice):
        return {
            decisions.MainAction.GAIN_FOOD: ["action:gain"],
            decisions.MainAction.LAY_EGGS: ["action:lay"],
            decisions.MainAction.DRAW_CARDS: ["action:draw"],
        }.get(ch.action, [])  # play a bird: the bird and habitat follow
    if isinstance(ch, decisions.PlayBirdChoice):
        return [f"card:{ch.bird.id}", f"hab:{ch.habitat.value}"]
    if isinstance(ch, decisions.FoodPaymentChoice):
        return [f"food:{f.value}" for f in FOODS for _ in range(ch.payment[f])]
    if isinstance(ch, decisions.FoodSubsetChoice):
        t = [f"die:{f.value}:plain" for f in FOODS for _ in range(ch.plain[f])]
        t += ["die:invertebrate:dual"] * ch.choice_inv + ["die:seed:dual"] * ch.choice_seed
        if ch.resets_birdfeeder and "up to" in d.prompt:
            m = re.search(r"up to (\d+)", d.prompt)
            if m and len(t) < int(m.group(1)):
                t.append("reset")
        return t
    if isinstance(ch, decisions.FoodChoice):
        return [f"die:{ch.food.value}:dual"] if ch.from_choice_die else [f"food:{ch.food.value}"]
    if isinstance(ch, decisions.BoardTargetChoice):
        return [f"slot:{ch.habitat.value}:{ch.slot}"]
    if isinstance(ch, decisions.BirdChoice):
        return [f"card:{ch.bird.id}"]
    if isinstance(ch, decisions.DrawSourceChoice):
        return [f"card:{ch.bird.id}"] if ch.source == "tray" and ch.bird else ["deck"]
    if isinstance(ch, (decisions.PayCostChoice, decisions.TuckActivateChoice)):
        return ["accept"]
    if isinstance(ch, decisions.ResetBirdfeederChoice):
        return ["reset"]
    if isinstance(ch, decisions.PlayedBirdChoice):
        for pl in gs.players:
            t = slot_tok(pl, ch.played_bird)
            if t:
                return [t]
        return []
    if isinstance(ch, decisions.HabitatChoice):
        return [f"hab:{ch.habitat.value}"]
    if isinstance(ch, decisions.BonusCardChoice):
        return [f"bonus:{BONUS_OURS.get(ch.bonus_card.name, ch.bonus_card.name)}"]
    if isinstance(ch, decisions.PlayerIdChoice):
        return [f"seat:{ch.player_id}"]
    return []


# ---------------------------------------------------------------------------
# Entry points, by our top frame

_FRAME_RE = re.compile(r"^(?:Power\()?(\w+)")


def fields(frame: str) -> dict[str, str]:
    return dict(re.findall(r"(\w+): (\w+(?:\(\d+\))?)", frame))


def seat_num(x: str) -> int:
    return int(re.search(r"\d+", x).group(0))


def run_entry(eng: core.Engine, rec: Recorder, st: dict, seat: int) -> str:
    """Run their engine from the point matching our top frame. Returns a note."""
    gs = eng.state
    top = st["stack"][-1] if st["stack"] else ""
    # The stack is exported bottom..top; take the top.
    kind = _FRAME_RE.match(top).group(1)
    f = fields(top)
    player = gs.players[seat]
    if kind in ("SetupDiscardBird", "SetupDiscardFood", "SetupKeepBonus"):
        return setup_entry(eng, rec, st, seat)
    if kind == "ChooseAction":
        eng._take_turn(rec)
        return "turn"
    if kind in ("PlayPick", "PlayHabitat"):
        src = f.get("src", "Action")
        hab = None
        if src.startswith("Extra"):
            m = re.search(r"Extra\((\w+)\)", top)
            hab = HAB[m.group(1).lower()] if m else None
        plays = actions.playable_bird_plays(player, hab)
        if kind == "PlayHabitat":
            card = BIRD[_ws_of_card_field(st, top)]
            plays = [(b, h) for b, h in plays if b.id == card.id]
        if not plays:
            return "no plays"
        choice = actions._ask_play_bird(eng, rec, player, plays, extra=src != "Action")
        actions.do_play_bird(eng, rec, choice.bird, choice.habitat)
        return "play"
    if kind == "PlayFood":
        card = BIRD[_ws_of_card_field(st, top)]
        paid = [int(x) for x in re.search(r"paid: \[([\d, ]+)\]", top).group(1).split(",")][:5]
        avail = state.FoodPool(counts=[player.food.counts[i] + paid[i] for i in range(5)])
        pays = [p for p in helpers.enumerate_payments(avail, card.food_cost) if all(p.counts[i] >= paid[i] for i in range(5))]
        if not pays:
            return "no payment"
        habitat = HAB[f["h"].lower()]
        d = decisions.PayBirdFoodDecision(
            player_id=seat,
            prompt=f"[{player.name}] pay for {card.name} in {habitat.value}",
            choices=[decisions.FoodPaymentChoice(label=p.format(), payment=p) for p in pays],
            bird=card,
            habitat=habitat,
        )
        ch = eng.ask(rec, d)
        # Tokens for what is still to pay.
        rec.log[-1] = (d, decisions.FoodPaymentChoice(
            label="rest", payment=state.FoodPool(counts=[ch.payment.counts[i] - paid[i] for i in range(5)])))
        return "payment"
    if kind == "PlayEggs":
        left = int(f["left"])
        for _ in range(left):
            actions.discard_an_egg(eng, rec, player, "play cost")
        return "egg cost"
    if kind == "TakeDice":
        left = int(f["left"])
        if f.get("action") == "true":
            if eng.combine_gain_food:
                actions.combined_feeder_gain(eng, rec, player, left)
            else:
                for _ in range(left):
                    actions._take_one_die_active(eng, rec, player)
            actions._convert_gain_food(eng, rec, player)
        else:
            for _ in range(left):
                actions.take_one_from_feeder(eng, rec, player, prompt="take 1 die")
        return "dice"
    if kind == "FoodBonus":
        actions._convert_gain_food(eng, rec, player)
        return "food trade"
    if kind == "LayEggs":
        for _ in range(int(f["left"])):
            actions.lay_one_egg(eng, rec, player)
        if len(st["stack"]) >= 2 and st["stack"][-2].startswith("EggBonus"):
            actions._convert_lay_eggs(eng, rec, player)
        return "lay"
    if kind == "EggBonus":
        actions._convert_lay_eggs(eng, rec, player)
        return "egg trade"
    if kind == "DrawCards":
        for _ in range(int(f["left"])):
            actions.draw_one_card(eng, rec, player)
        if len(st["stack"]) >= 2 and st["stack"][-2].startswith("CardBonus"):
            actions._convert_draw_cards(eng, rec, player)
        return "draw"
    if kind == "CardBonus":
        actions._convert_draw_cards(eng, rec, player)
        return "card trade"
    if kind == "OfferBrown":
        habitat = HAB[f["h"].lower()]
        col = int(f["col"])
        for pb in reversed(player.board[habitat][: col + 1]):
            if pb.bird.color == cards.PowerColor.BROWN:
                pb.activations += 1
                powers_pkg.dispatch_power(eng, rec, player, pb, habitat, "activate")
        return "brown"
    if kind == "OfferWhite":
        habitat = HAB[f["h"].lower()]
        pb = player.board[habitat][int(f["c"])]
        powers_pkg.dispatch_power(eng, rec, player, pb, habitat, "play")
        return "white"
    if kind == "EndTurnDiscard":
        eng._ask_turn_end_discards(rec, player)
        return "eot discard"
    if kind == "OfferPink":
        return pink_entry(eng, rec, st, seat, top)
    if kind in GENERIC:
        return generic_entry(eng, rec, st, seat, kind, top)
    raise Unmapped(kind)


def pink_entry(eng: core.Engine, rec: Recorder, st: dict, seat: int, top: str) -> str:
    from wingspan.engine import reactors

    slot = int(re.search(r"slot: (\d+)", top).group(1))
    habitat, c = HAB_IDX[slot // 5], slot % 5
    player = eng.state.players[seat]
    pb = player.board[habitat][c]
    for eff in pb.bird.power.effects:
        rec.log.append(("power", pb.bird.id))
        k = eff.kind
        if k == cards.EffectKind.PINK_LAY_EGG_ON_NEST:
            reactors.fire_pink_lay_egg(eng, player, pb, habitat, eff)
        elif k == cards.EffectKind.PINK_PREDATOR_FEEDER:
            actions.take_one_from_feeder(eng, rec, player, prompt="pink: 1 die")
        elif k == cards.EffectKind.PINK_PLAY_BIRD_TUCK:
            reactors._react_tuck_from_hand(eng, player, pb, eff)
        return f"pink {k.value}"
    raise Unmapped("pink without effect")


# Our power frames answered by one of their decision classes, its choices
# built from our legal steps (1:1).
GENERIC = {
    "LayNest": decisions.LayEggDecision,
    "LayEach": decisions.LayEggDecision,
    "PickEgg": decisions.RemoveEggDecision,
    "TuckHand": decisions.BirdPowerTuckFromHandDecision,
    "TuckCardTo": decisions.BirdPowerTuckFromHandDecision,
    "TuckSelf": decisions.BirdPowerTuckFromHandDecision,
    "TuckBehind": decisions.BirdPowerTuckFromHandDecision,
    "BonusKeep": decisions.BirdPowerPickBonusCardDecision,
    "PoolPick": decisions.BirdPowerPickBirdFromHandDecision,
    "DrawnPick": decisions.BirdPowerPickBirdFromHandDecision,
    "ChooseFirst": decisions.BirdPowerPickGainOrderDecision,
    "GainChoice": decisions.GainFoodDecision,
    "FeederGain": decisions.GainFoodDecision,
    "GainOrTrade": decisions.GainFoodDecision,
    "AllGainPick": decisions.GainFoodDecision,
    "PoolDraw": decisions.DrawCardsPickSourceDecision,
    "TrayPick": decisions.DrawCardsPickSourceDecision,
    "CacheChoice": decisions.AcceptExchangeDecision,
    "RemoveDie": decisions.GainFoodDecision,
    "DiscardTuck": decisions.SpendFoodDecision,
    "DiscardEach": decisions.SpendFoodDecision,
    "TradeGive": decisions.SpendFoodDecision,
    "TradeGet": decisions.GainFoodDecision,
    "RepeatPick": decisions.BirdPowerPickPlayedBirdDecision,
    "StealFood": decisions.GainFoodDecision,
    "StealPick": decisions.BirdPowerPickGainOrderDecision,
    "ChooseOther": decisions.BirdPowerPickGainOrderDecision,
}

_STEP_RE = re.compile(r"^(\w+)(?:\((.*)\))?$")


def generic_entry(eng: core.Engine, rec: Recorder, st: dict, seat: int, kind: str, top: str) -> str:
    cls = GENERIC[kind]
    player = eng.state.players[seat]
    tray = st["tray"]
    choices: list = []
    legal = list(LEGAL)
    if "Reset" in legal:
        # Their feeder gains offer the reset first, as its own decision.
        d = decisions.ResetBirdfeederDecision(
            player_id=seat,
            prompt=f"[{player.name}] feeder shows one face; reroll it first?",
            choices=[decisions.ResetBirdfeederChoice(label="reset"), decisions.SkipChoice(label="as is")],
        )
        if isinstance(eng.ask(rec, d), decisions.ResetBirdfeederChoice):
            return f"generic {kind}: reset"
        legal.remove("Reset")
    if cls not in _TAKES_SKIP and len([x for x in legal if x not in ("Stop", "No")]) > 0:
        legal = [x for x in legal if x not in ("Stop", "No")]
    for step in legal:
        m = _STEP_RE.match(step)
        name, arg = m.group(1), m.group(2) or ""
        if name == "Slot":
            h, c = arg.split(", ")
            habitat = HAB[h.lower()]
            if cls is decisions.BirdPowerPickPlayedBirdDecision:
                choices.append(decisions.PlayedBirdChoice(label=step, played_bird=player.board[habitat][int(c)]))
            else:
                choices.append(decisions.BoardTargetChoice(label=step, habitat=habitat, slot=int(c)))
        elif name == "Food":
            choices.append(decisions.FoodChoice(label=step, food=cards.Food(arg.lower())))
        elif name == "Die":
            face, food = arg.split(", ")
            choices.append(decisions.FoodChoice(label=step, food=cards.Food(food.lower()), from_choice_die=face == "InvertebrateSeed"))
        elif name == "Card":
            w = OUR_TO_WS[int(re.search(r"\d+", arg).group(0))]
            if cls is decisions.DrawCardsPickSourceDecision and w in tray:
                choices.append(decisions.DrawSourceChoice(label=step, source="tray", tray_index=tray.index(w), bird=BIRD[w]))
            else:
                choices.append(decisions.BirdChoice(label=step, bird=BIRD[w]))
        elif name == "Deck":
            choices.append(decisions.DrawSourceChoice(label=step, source="deck"))
        elif name == "Bonus":
            b = OUR_BONUS[int(re.search(r"\d+", arg).group(0))]
            choices.append(decisions.BonusCardChoice(label=step, bonus_card=BONUS[b]))
        elif name == "Seat":
            choices.append(decisions.PlayerIdChoice(label=step, player_id=int(re.search(r"\d+", arg).group(0))))
        elif name in ("Stop", "No"):
            choices.append(decisions.SkipChoice(label=step))
        elif name == "Yes":
            ledger = {"gained_cache_count": 1} if kind == "CacheChoice" else {}
            choices.append(decisions.PayCostChoice(label=step, **ledger))
        else:
            raise Unmapped(f"{kind}: step {step}")
    if cls is decisions.AcceptExchangeDecision and not any(isinstance(c, decisions.SkipChoice) for c in choices):
        raise Unmapped(f"{kind}: no skip")
    d = cls(player_id=seat, prompt=f"[{player.name}] {kind}", choices=choices)
    eng.ask(rec, d)
    return f"generic {kind}"


LEGAL: list[str] = []

_TAKES_SKIP = (
    decisions.LayEggDecision,
    decisions.RemoveEggDecision,
    decisions.GainFoodDecision,
    decisions.SpendFoodDecision,
    decisions.AcceptExchangeDecision,
    decisions.ActivateTuckDecision,
)


class Unmapped(Exception):
    pass


def _ws_of_card_field(st: dict, top: str) -> int:
    """Our `card: N` field is our dense id; the export maps hands to wingsearch
    ids, so find it via the table the hello sent."""
    our = int(re.search(r"card: (\d+)", top).group(1))
    return OUR_TO_WS[our]


OUR_TO_WS: dict[int, int] = {}
WS_TO_OUR: dict[int, int] = {}
OUR_BONUS: dict[int, str] = {}


def setup_entry(eng: core.Engine, rec: Recorder, st: dict, seat: int) -> str:
    gs = eng.state
    P = st["players"][seat]
    player = gs.players[seat]
    seen = set(P["seen"])
    dealt = [BIRD[w] for w in P["hand"]]
    dealt_bonus = [BONUS[b] for b in P["bonus"]]
    player.hand = list(dealt)
    player.food = state.FoodPool(counts=[1, 1, 1, 1, 1])
    player.bonus_cards = []
    if seen:
        # A setup already under way (a plan broke): we cannot redo it.
        raise Unmapped("setup resumed")
    agents_ = [rec] * len(gs.players)
    eng._resolve_setup_choice(player, agents_, dealt, dealt_bonus, defer_bonus=True, defer_food=True)
    # Their log: SetupDecision (kept birds), bonus pick, food keep.
    out: list[str] = []
    kept_birds = None
    kept_food = None
    bonus = None
    for item in rec.log:
        d, ch = item
        if isinstance(ch, decisions.SetupChoice):
            kept_birds = list(ch.kept_cards)
        elif isinstance(ch, decisions.BonusCardChoice):
            bonus = ch.bonus_card
        elif isinstance(ch, decisions.FoodSubsetChoice):
            kept_food = list(ch.plain.counts)
    if kept_birds is None:
        raise Unmapped("setup: no keep")
    n_kept = len(kept_birds)
    if kept_food is None:  # forced: 0 kept keeps all food, 5 kept none
        kept_food = [1] * 5 if n_kept == 0 else [0] * 5 if n_kept == 5 else list(player.food.counts)
    if bonus is None:
        bonus = dealt_bonus[0] if len(dealt_bonus) == 1 else None
    kept_ids = {b.id for b in kept_birds}
    out += sorted((f"card:{b.id}" for b in dealt if b.id not in kept_ids), key=_sort_key)
    out.append("stop")
    out += [f"food:{FOODS[i].value}" for i in range(5) if kept_food[i] == 0]
    if bonus is not None:
        out.append(f"bonus:{BONUS_OURS.get(bonus.name, bonus.name)}")
    rec.log = []
    rec.setup_tokens = out
    return "setup"


# ---------------------------------------------------------------------------


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--agent", default="net", choices=["net", "random"])
    ap.add_argument("--seed", type=int, default=0)
    args = ap.parse_args()
    torch.set_num_threads(1)
    rng = random.Random(args.seed)
    device = torch.device("cpu")
    if args.agent == "net":
        rd = release.release_dir()
        net, cfg = loaders.load_policy_net(rd / "last.pt", device)
        net.eval()
        setup_net = loaders.load_setup_net(rd, device)
        their = policy.greedy_agent(net, device, setup_net=setup_net)
    else:
        their = agents.random_agent(random.Random(args.seed))
    out = sys.stdout
    for line in sys.stdin:
        q = json.loads(line)
        if q["op"] == "hello":
            for k, v in q.get("our_to_ws", {}).items():
                OUR_TO_WS[int(k)] = v
                WS_TO_OUR[v] = int(k)
            for k, v in q.get("our_bonus", {}).items():
                OUR_BONUS[int(k)] = v
            out.write(json.dumps({"ok": True, "agent": args.agent}) + "\n")
            out.flush()
            continue
        seat = q["seat"]
        st = q["state"]
        LEGAL[:] = q["legal"]
        reply: dict
        try:
            gs = build(st, seat, rng)
            rec = Recorder(seat, their)
            rec.setup_tokens = None
            eng = core.Engine(gs, agents=[rec] * st["n"], combine_gain_food=True, verbose_turn_log=False)
            _ACTIVE.append(rec)
            why = ""
            try:
                why = run_entry(eng, rec, st, seat)
                why += ": ran to the end"
            except StopSim as e:
                why = f"stopped: {e}"
            finally:
                _ACTIVE.pop()
            plan = rec.setup_tokens if rec.setup_tokens is not None else tokens(rec.log, gs)
            reply = {"plan": plan, "why": why}
        except Unmapped as e:
            reply = {"plan": [], "why": f"unmapped: {e}"}
        except Exception as e:  # a bridge bug: report, let xarena fall back
            reply = {"plan": [], "why": f"error: {type(e).__name__}: {e}", "trace": traceback.format_exc()[-1500:]}
        out.write(json.dumps(reply) + "\n")
        out.flush()


if __name__ == "__main__":
    main()
