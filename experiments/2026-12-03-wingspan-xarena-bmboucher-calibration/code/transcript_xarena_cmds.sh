# Bash tool inputs (commands, inline scripts and code edits) recovered from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/ 70fd10a3-2358-434a-988c-466f8bf991fc.jsonl
# between 2026-12-03T16:30 and 2026-12-03T19:40 UTC (matching ['xarena']); verbatim, in order. Paths under data/ are the data.nosync symlink. Code edits shown here were later committed (see the record).
# Never committed. Copied by the 2026-12-21 Wingspan backfill.

# ---- 2026-12-03T16:44:51 UTC ----
python3 - <<'EOF'
import re
p='src/bin/xarena.rs'
s=open(p).read()
s=s.replace('''let hello = b.call(&json!({"op": "hello"}))?;''','''let table: serde_json::Map<String, Value> = (0..wingspan::data::BIRDS.len())
            .map(|i| (i.to_string(), json!(wingspan::data::BIRDS[i].ws_id)))
            .collect();
        let hello = b.call(&json!({"op": "hello", "our_to_ws": table}))?;''')
open(p,'w').write(s)
EOF
cargo build --release --bin xarena 2>&1 | grep -E "^(error|warning)" -A6 | head -20; mkdir -p data.nosync/xarena && time ./target/release/xarena --ours greedy3 --theirs net --pairs 1 --threads 2 --out data.nosync/xarena/smoke.jsonl 2>&1 | tail -30

# ---- 2026-12-03T16:45:14 UTC ----
python3 - <<'EOF'
p='tools/xbridge/bridge.py'
s=open(p).read()
s=s.replace('''BONUS = {b.name: b for b in BONUSES}''','''BONUS = {b.name: b for b in BONUSES}
# Our name -> theirs, where the two card lists differ.
BONUS_ALIAS = {"Omnivore Expert": "Omnivore Specialist"}
for _ours, _theirs in BONUS_ALIAS.items():
    BONUS[_ours] = BONUS[_theirs]
BONUS_OURS = {v: k for k, v in BONUS_ALIAS.items()}''')
s=s.replace('''return [f"bonus:{ch.bonus_card.name}"]''','''return [f"bonus:{BONUS_OURS.get(ch.bonus_card.name, ch.bonus_card.name)}"]''')
s=s.replace('''out.append(f"bonus:{bonus.name}")''','''out.append(f"bonus:{BONUS_OURS.get(bonus.name, bonus.name)}")''')
open(p,'w').write(s)
EOF
rm -f data.nosync/xarena/smoke*; ./target/release/xarena --ours greedy3 --theirs net --pairs 1 --threads 2 --out data.nosync/xarena/smoke.jsonl 2>&1 | grep -A30 fallback_by | head -30; python3 -c "
import json,collections
c=collections.Counter()
for l in open('data.nosync/xarena/smoke.notes.jsonl'):
    v=json.loads(l); c[v['why'][:120]]+=1
for k,n in c.most_common(20): print(n,k)
"

# ---- 2026-12-03T16:45:37 UTC ----
python3 - <<'EOF'
p='tools/xbridge/bridge.py'
s=open(p).read()
s=s.replace('''powers_pkg.dispatch_power = _dispatch_marked
''','''powers_pkg.dispatch_power = _dispatch_marked

_orig_ask = core.Engine.ask


def _ask_recorded(self, agent, decision):
    """Forced (single-choice) decisions never reach the agent: record them too,
    since our engine may still ask them."""
    ch = _orig_ask(self, agent, decision)
    if _ACTIVE and len(decision.choices) == 1 and decision.player_id == _ACTIVE[-1].seat:
        _ACTIVE[-1].log.append((decision, ch))
    return ch


core.Engine.ask = _ask_recorded
''')
s=s.replace('''        ch = eng.ask(rec, d)
        if len(pays) == 1:
            rec.log.append((d, ch))
''','''        ch = eng.ask(rec, d)
''')
open(p,'w').write(s)
p='src/bin/xarena.rs'
s=open(p).read()
s=s.replace('''                    if legal.len() == 1 {
                        c.forced += 1;
                        legal[0]''','''                    if legal.len() == 1 {
                        // Consume a token that answers it, if the plan has one.
                        let _ = plans[m.idx()].take(&legal);
                        c.forced += 1;
                        legal[0]''')
open(p,'w').write(s)
EOF
cargo build --release --bin xarena 2>&1 | grep -E "^error" -A6; rm -f data.nosync/xarena/smoke*; ./target/release/xarena --ours greedy3 --theirs net --pairs 2 --threads 4 --out data.nosync/xarena/smoke.jsonl 2>&1 | grep -B2 -A20 fallback_by | head -30; python3 -c "
import json,collections
c=collections.Counter()
for l in open('data.nosync/xarena/smoke.notes.jsonl'):
    v=json.loads(l); c[v['why'][:120]]+=1
for k,n in c.most_common(20): print(n,k)
"

# ---- 2026-12-03T16:47:12 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan && python3 - <<'EOF'
p='tools/xbridge/bridge.py'
s=open(p).read()

# 1. Sorting runs + reverse tables.
s=s.replace('''def tokens(log: list, gs: SimState) -> list[str]:
    out: list[str] = []
    i = 0''','''def _sort_key(tok: str):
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
    i = 0''')
s=s.replace('''        d, ch = item
        out += choice_tokens(d, ch, gs)
        i += 1
    return out''','''        d, ch = item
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
        out[start:] = sorted(out[start:], key=_sort_key)''')
s=s.replace('''            out.append(f"power:{item[1]}:yes")
            i += 1
            continue''','''            _sort_run(out, run_start)
            run_cls, run_start = None, len(out) + 1
            out.append(f"power:{item[1]}:yes")
            i += 1
            continue''')
s=s.replace('''                out.append(f"power:{item[1]}:{'no' if isinstance(nxt[1], decisions.SkipChoice) else 'yes'}")
                i += 2''','''                _sort_run(out, run_start)
                run_cls, run_start = None, len(out) + 1
                out.append(f"power:{item[1]}:{'no' if isinstance(nxt[1], decisions.SkipChoice) else 'yes'}")
                i += 2''')
s=s.replace('''OUR_TO_WS: dict[int, int] = {}''','''OUR_TO_WS: dict[int, int] = {}
WS_TO_OUR: dict[int, int] = {}
OUR_BONUS: dict[int, str] = {}''')
s=s.replace('''            for k, v in q.get("our_to_ws", {}).items():
                OUR_TO_WS[int(k)] = v''','''            for k, v in q.get("our_to_ws", {}).items():
                OUR_TO_WS[int(k)] = v
                WS_TO_OUR[v] = int(k)
            for k, v in q.get("our_bonus", {}).items():
                OUR_BONUS[int(k)] = v''')
# setup discards in our id order
s=s.replace('''    out += [f"card:{b.id}" for b in dealt if b.id not in kept_ids]''','''    out += sorted((f"card:{b.id}" for b in dealt if b.id not in kept_ids), key=_sort_key)''')

# 2. Pink + generic power frames.
s=s.replace('''    if kind == "EndTurnDiscard":
        eng._ask_turn_end_discards(rec, player)
        return "eot discard"
    raise Unmapped(kind)''','''    if kind == "EndTurnDiscard":
        eng._ask_turn_end_discards(rec, player)
        return "eot discard"
    if kind == "OfferPink":
        return pink_entry(eng, rec, st, seat, top)
    if kind in GENERIC:
        return generic_entry(eng, rec, st, seat, kind, top)
    raise Unmapped(kind)


def pink_entry(eng: core.Engine, rec: Recorder, st: dict, seat: int, top: str) -> str:
    from wingspan.engine import reactors

    slot = int(re.search(r"slot: (\\d+)", top).group(1))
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

_STEP_RE = re.compile(r"^(\\w+)(?:\\((.*)\\))?$")


def generic_entry(eng: core.Engine, rec: Recorder, st: dict, seat: int, kind: str, top: str) -> str:
    cls = GENERIC[kind]
    player = eng.state.players[seat]
    tray = st["tray"]
    choices: list = []
    for step in LEGAL:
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
            w = OUR_TO_WS[int(re.search(r"\\d+", arg).group(0))]
            if cls is decisions.DrawCardsPickSourceDecision and w in tray:
                choices.append(decisions.DrawSourceChoice(label=step, source="tray", tray_index=tray.index(w), bird=BIRD[w]))
            else:
                choices.append(decisions.BirdChoice(label=step, bird=BIRD[w]))
        elif name == "Deck":
            choices.append(decisions.DrawSourceChoice(label=step, source="deck"))
        elif name == "Bonus":
            b = OUR_BONUS[int(re.search(r"\\d+", arg).group(0))]
            choices.append(decisions.BonusCardChoice(label=step, bonus_card=BONUS[b]))
        elif name == "Seat":
            choices.append(decisions.PlayerIdChoice(label=step, player_id=int(re.search(r"\\d+", arg).group(0))))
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


LEGAL: list[str] = []''')
s=s.replace('''        seat = q["seat"]
        st = q["state"]''','''        seat = q["seat"]
        st = q["state"]
        LEGAL[:] = q["legal"]''')
open(p,'w').write(s)

p='src/bin/xarena.rs'
s=open(p).read()
s=s.replace('''        let hello = b.call(&json!({"op": "hello", "our_to_ws": table}))?;''','''        let bonus: serde_json::Map<String, Value> = (0..wingspan::data::BONUS_CARDS.len())
            .map(|i| (i.to_string(), json!(wingspan::data::BONUS_CARDS[i].name)))
            .collect();
        let hello = b.call(&json!({"op": "hello", "our_to_ws": table, "our_bonus": bonus}))?;''')
open(p,'w').write(s)
EOF
grep -n "bonus_limbo" src/xbridge.rs; cargo build --release --bin xarena 2>&1 | grep -E "^error" -A6; rm -f data.nosync/xarena/smoke*; ./target/release/xarena --ours greedy3 --theirs net --pairs 4 --threads 8 --out data.nosync/xarena/smoke.jsonl 2>&1 | grep -B2 -A26 fallback_by | head -40; python3 -c "
import json,collections
c=collections.Counter()
for l in open('data.nosync/xarena/smoke.notes.jsonl'):
    v=json.loads(l); c[v['why'][:100]]+=1
for k,n in c.most_common(25): print(n,k)
"

# ---- 2026-12-03T16:47:33 UTC ----
python3 - <<'EOF'
p='tools/xbridge/bridge.py'
s=open(p).read()
s=s.replace('''    cls = GENERIC[kind]
    player = eng.state.players[seat]
    tray = st["tray"]
    choices: list = []
    for step in LEGAL:''','''    cls = GENERIC[kind]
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
    for step in legal:''')
s=s.replace('''LEGAL: list[str] = []''','''LEGAL: list[str] = []

_TAKES_SKIP = (
    decisions.LayEggDecision,
    decisions.RemoveEggDecision,
    decisions.GainFoodDecision,
    decisions.SpendFoodDecision,
    decisions.AcceptExchangeDecision,
    decisions.ActivateTuckDecision,
)''')
open(p,'w').write(s)
EOF
rm -f data.nosync/xarena/smoke*; ./target/release/xarena --ours greedy3 --theirs net --pairs 8 --threads 8 --out data.nosync/xarena/smoke.jsonl 2>&1 | grep -A6 fallback_by; python3 -c "
import json
for l in open('data.nosync/xarena/smoke.notes.jsonl'):
    v=json.loads(l)
    print(v['frame']); print(' legal',v['legal']); print(' plan',v['plan'], v['why'][:300]); print()
"; cat ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/memory/wingspan-training-improvement.md | head -40

# ---- 2026-12-03T16:48:18 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan && PY=../../ext.nosync/bmboucher-wingspan/.venv/bin/python; ($PY -I tools/xbridge/native_selfplay.py --games 200 --out data.nosync/xarena/native_greedy.jsonl > data.nosync/xarena/native_greedy.log 2>&1 &) ; ($PY -I tools/xbridge/native_selfplay.py --games 200 --sample --out data.nosync/xarena/native_sample.jsonl > data.nosync/xarena/native_sample.log 2>&1 &); ./target/release/xarena --ours theirs --theirs net --pairs 100 --threads 2 --out data.nosync/xarena/calib_bridge.jsonl 2>&1 | tail -25

# ---- 2026-12-03T16:50:42 UTC ----
time ./target/release/xarena --ours 'mcts:200:rollout,greedy3=0,fastdet=1' --theirs net --pairs 10 --threads 2 --out data.nosync/xarena/mcts200_vs_net.jsonl 2>&1 | tail -28; python3 -c "
import json,statistics as S
for f in ['native_greedy','native_sample']:
    r=[json.loads(l)['scores'] for l in open(f'data.nosync/xarena/{f}.jsonl')]
    a=[x for s in r for x in s]
    print(f,len(r),'mean %.2f'%S.mean(a),'±%.2f'%(1.96*S.stdev(a)/len(a)**.5),'seat0 %.1f seat1 %.1f'%(S.mean(s[0] for s in r),S.mean(s[1] for s in r)))
"

# ---- 2026-12-03T16:51:00 UTC ----
time ./target/release/xarena --ours 'mcts:2000:rollout,greedy3=0,fastdet=1' --theirs net --pairs 5 --threads 2 --out data.nosync/xarena/mcts2000_vs_net.jsonl 2>&1 | grep -E "margin|mean_score|win_share" -A2

# ---- 2026-12-03T19:28:56 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan && mkdir -p data/xarena && ./data/runs/c2b/bin/xarena --ours "mcts:200:$PWD/data/runs/c2b/nets/gen0007.safetensors,mix=0.5,greedy3=0,blas=1,fastdet=1" --theirs net --pairs 50 --threads 2 --out data/xarena/c2b_gen7_at200.jsonl > data/xarena/c2b_gen7_at200.log 2>&1; python3 -c "
import json;s=json.load(open('data/xarena/c2b_gen7_at200.summary.json'));print(s['our_mean_score'],s['their_mean_score'],s['our_margin'],s['our_win_share'])"

