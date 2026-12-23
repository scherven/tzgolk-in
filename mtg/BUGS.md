# MTG bug ledger

Known rules-engine bugs, open and fixed. One entry per bug, not per card. When one is fixed, set its status to fixed with the commit; don't delete it.

| ID | Cards | What goes wrong | Harm | Status |
|---|---|---|---|---|
| MTG-1 | Midnight Snack (70 cards share the shape) | Ability offered when the only opponent has hexproof, then refused | Low: a dead option, the game is unaffected | fixed in phase f6c3104456 on `tzgolk/fix-sweep`; not in `tzgolk/base` yet, so the programs in use still have it |
| MTG-2 | Cat Collector, Vanguard Seraph | "First time you gain life" is treated as "once per turn" | Low to medium: wrong rule, and silent | open, deferred by the user 2026-12-22 |
| MTG-3 | Syr Ginger, the Meal Ender (WOE) | "Sacrifice this: you gain life equal to its power" gives no life | Low: not in FDN or DSK | open, found by the floor's card sweep 2026-12-22, not looked into |
| MTG-4 | Chandra, Flameshaper | −4 deals 8 damage to every target instead of 8 divided among them | Medium when she is played (mythic): up to 8 targets take 8 each | open, found by comparing engines 2026-12-22, cause not looked into |

## MTG-1: "target opponent" abilities offered against a hexproof player
- **Seen:** FDN play check, 72 refusals in 1 game of 600 (opponent had Crystal Barricade).
- **Cause:** the shortcut `has_legal_target_with_context` (`crates/engine/src/game/targeting.rs:813`) counts the opponent's permanents as targets for a player-only filter. The full target list doesn't. The bug is in upstream phase too.
- **Fix (f6c3104456):** for a filter that can only mean players, the shortcut now asks the full target list. Test: `midnight_snack_is_not_offered_against_a_hexproof_opponent`, which fails without the fix and passes with it.
- **Record:** `experiments/2026-12-22-midnight-snack-trace`.

## MTG-2: first life gain each turn
- **Text:** Cat Collector: "Whenever you gain life for the first time during each of your turns, create a 1/1 white Cat." Vanguard Seraph: "Whenever you gain life for the first time each turn, surveil 1."
- **Wrong when:** you gained life earlier in the turn, before the card was in play. The next gain still triggers it; under the rules it shouldn't.
- **Right when:** the card was already in play for the turn's first life gain.
- **Cause:** the text becomes a once-per-turn limit that counts the trigger's own firings, not life-gain events.
- **Fix:** number each player's life-gain events per turn and trigger only on the first. About 160 places build those events.
- **Keep:** the test that Cat Collector and Dazzling Angel don't loop.
- **Record:** `mtg/FDN_AUDIT.md`, `experiments/2026-12-22-phase-merge-and-card-fixes`.

## MTG-3: life equal to the power of a creature sacrificed as the cost
- **Text:** Syr Ginger, the Meal Ender: "{2}, {T}, Sacrifice Syr Ginger: You gain life equal to its power."
- **Seen:** in the card sweep the ability resolved in the upkeep and no life total changed. By the rules it uses the power it last had (CR 608.2h).
- **Not known:** the cause, and whether other cards with this shape are hit.
- **Record:** `experiments/2026-12-22-floor-card-sweep`.

## MTG-4: Chandra, Flameshaper's damage isn't divided
- **Text:** "[−4]: Chandra deals 8 damage divided as you choose among any number of target creatures and/or planeswalkers."
- **Seen:** with five targets of 14 toughness in all, every one died. The engine asks for the targets, then never for the division (no `DistributeAmong`), though her card data has `"distribute":{"type":"Damage"}`.
- **Not known:** the cause, and whether other planeswalkers or abilities that divide damage are hit.
- **Record:** `experiments/2026-12-22-infra-antikythera-test`.
