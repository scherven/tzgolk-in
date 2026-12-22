# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/edit_audit.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
p='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/option_audit.py'; s=open(p).read()
def sub(a,b,n=1):
    global s
    assert s.count(a)>=1,(s.count(a),a[:90]); s=s.replace(a,b,n)
sub('''  cut    the list holds fewer answers than the rules allow
  blind  two different answers look the same to the play net (play.rs,
         `action_features` and `semantic`), apart from their place in the list
         and the heuristic's score
''','''  cut      the list holds fewer answers than the rules allow
  blind    two different answers look the same to the play net (play.rs,
           `action_features` and `semantic`), apart from their place in the
           list and the heuristic's score
  outside  phase's own AI (`phase:hard:play=1:hdraft`) chose an attack or a set
           of blocks that is not in the list, so our agents could not have
''')
sub('''# Actions about one card that the net sees without the card (no name, no features).
NO_CARD = {"TurnFaceUp", "UnlockRoomDoor", "CrewVehicle", "SaddleMount", "ActivateStation", "Equip", "Foretell", "CastSpellForFree", "CastPreparedCopy",
           "ActivateNinjutsu", "CastSpellAsSneak", "CastSpellAsWebSlinging", "ChooseLegend", "ChooseUntap", "HarmonizeTap", "ChooseModalFace",
           "ChooseAlternativeCast"}
''','''# Actions about one card that the net sees without the card (no name, no features).
NO_CARD = {"TurnFaceUp", "UnlockRoomDoor", "CrewVehicle", "SaddleMount", "ActivateStation", "Equip", "Foretell", "CastSpellForFree", "CastPreparedCopy",
           "ActivateNinjutsu", "CastSpellAsSneak", "CastSpellAsWebSlinging", "ChooseLegend", "ChooseUntap", "HarmonizeTap"}
# Answers the net knows only by their place in the list, which is the same every time.
BY_PLACE = {"SelectModes", "ChooseBranch", "ChooseX", "OrderTriggers", "ChooseModalFace", "ChooseAlternativeCast", "ChoosePile", "SubmitPilePartition",
            "DecideOptionalEffect", "DecideOptionalCost", "ChooseTopOrBottom", "ChooseOption", "ChooseManaColor", "PayUnlessCost",
            "ChooseResolutionOptionalPaymentBranch", "ChooseCastingVariant", "ChooseReplacement"}
''')
sub('''        ids, sizes = {i for s in sel for i in s}, {len(s) for s in sel}
        full = sum(math.comb(len(ids), k) for k in sizes)
''','''        ids, sizes = {i for s in sel for i in s}, {len(s) for s in sel}
        if kind == "RevealChoice" and len(ids) > 2 and sizes == {0, 1, len(ids)}:
            sizes = set(range(len(ids) + 1))  # "any number": none, all, each single card
        full = sum(math.comb(len(ids), k) for k in sizes)
        if len(sel) in (64, 100, 128):  # stopped at a cap
            full = max(full, len(sel) + 1)
''')
sub('''    seen = collections.defaultdict(set)
    ability = collections.defaultdict(set)
    hidden = 0
''','''    if kind == "DeclareAttackers":
        whom = collections.defaultdict(set)
        for o in options:
            if len(values(o, "attacks")) == 1:
                whom[values(o, "attacks")[0]].add(o)
        if any(len(w) > 1 for w in whom.values()):
            out.append("whom a creature attacks (player or planeswalker)")
    seen = collections.defaultdict(set)
    ability = collections.defaultdict(set)
    hidden = 0
''')
sub('''        elif k in NO_CARD:
            hidden += 1
''','''        elif k in NO_CARD:
            hidden += 1
        elif k in BY_PLACE and "by its place only" not in out:
            out.append("by its place only")
''')
sub('''def count_game(g: dict, mv: dict) -> dict:
    d, cut, order, blinds, size, casts = (collections.Counter() for _ in range(6))
    alone = 0
    for x in g["decisions"]:
''','''def combat(kind: str, options: list[str], chosen) -> str | None:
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


def count_game(g: dict, mv: dict) -> dict:
    d, cut, order, blinds, size, casts, fight, outside = (collections.Counter() for _ in range(8))
    alone, last = 0, None
    for x in g["decisions"]:
''')
sub('''        if len(opts) > 64:
            size["more than 64 options"] += 1
''','''        if sum(len(values(o, "cards")) != 1 and not o.startswith(("CastSpell", "PlayLand", "ActivateAbility", "ChooseTarget")) for o in opts) > 63:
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
''')
sub('''"blind": dict(blinds), "size": dict(size), "casts": dict(casts),
            "end"''','''"blind": dict(blinds), "size": dict(size), "casts": dict(casts),
            "fight": dict(fight), "outside": dict(outside), "end"''')
sub('''        return {"per_100_games": round(100 * x.mean(), 1), "ci95": round(196 * x.std(ddof=1) / n ** 0.5, 1), "games_with": round(float((x > 0).mean()), 4)}''',
'''        return {"per_100_games": round(float(100 * x.mean()), 1), "ci95": round(float(196 * x.std(ddof=1) / n ** 0.5), 1), "games_with": round(float((x > 0).mean()), 4)}''')
sub('''"one_option": round(np.mean([g["one_option"] for g in games]), 1), "decisions_per_game": round(np.mean([sum(g["decisions"].values()) for g in games]), 1),
           "kinds": {}, "blind": {}, "casts": {}}''','''"one_option": round(float(np.mean([g["one_option"] for g in games])), 1),
           "decisions_per_game": round(float(np.mean([sum(g["decisions"].values()) for g in games])), 1), "kinds": {}}''')
a=s.index('    for b in sorted({k for g in games for k in g["blind"]}):'); b=s.index('    return out\n\n\ndef show(')
s=s[:a]+'''    for part in ("blind", "casts", "fight", "outside"):
        out[part] = {b: rate(part, b) for b in sorted({k for g in games for k in g[part]})}
    for b in ("more unnamed options than places", "later target of one spell"):
        out[b] = rate("size", b)
'''+s[b:]
a=s.index('    print("| What the net can\'t see'); b=s.index('def mana_values(')
s=s[:a]+'''    for part, label in (("blind", "What the net can't see"), ("outside", "Chosen outside the list"), ("fight", "Combat choices"), ("casts", "Lands paying for a cast")):
        if s[part]:
            print(f"| {label} | per 100 games | games with it |\\n|---|---|---|")
            for b, r in s[part].items():
                print(f"| {b} | {r['per_100_games']} ±{r['ci95']} | {r['games_with']:.1%} |")
    for b in ("more unnamed options than places", "later target of one spell"):
        print(f"{b}: {s[b]['per_100_games']} ±{s[b]['ci95']} per 100 games, {s[b]['games_with']:.1%} of games")


'''+s[b:]
a=s.index('def mana_values('); b=s.index('def main():'); s=s[:a]+s[b:]
open(p,'w').write(s)
print('edited')
