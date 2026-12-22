# Foundations (FDN): misparse audit (2026-12-21)

Phase's coverage marks all 281 draftable FDN cards as supported. That check misses parses that are valid but play differently from the card text; ORI had several (see `ORI_CHECK.md`). So every FDN card was read by hand.

**Method.**
- `mtg/tools/parse_dump.py fdn` wrote each card's Oracle text next to the program phase runs (`card-data.json` from `tzgolk/base` at 996879e, Dec 16), in five chunks.
- Five reviewers each compared every clause of one chunk with its program: targets and filters, amounts, durations, conditions, optionality, trigger events, costs and modes.
- Any shape that looked odd was checked against phase's type definitions, its engine code or its existing tests before being called a bug.
- Findings and the list of checked cards for each chunk: `mtg/data.nosync/fdn-audit/findings-{1..5}.md`.
- None of this ran cards in a game. The play check (`set_check.py`) covers that separately.

## Result: 281 of 281 cards checked, 1 bug and 2 edge cases of one pattern

| Card | Rarity | Oracle | What phase does | Proof | Confidence |
|---|---|---|---|---|---|
| Secluded Courtyard | U | Coloured mana spendable "to cast a creature spell of the chosen type or activate an ability of a creature source of the chosen type" | The mana can't pay for activated abilities, only for casting | `"restrictions":["ChosenCreatureType"]` becomes `ManaRestriction::OnlyForCreatureType`, and `allows_activation` returns false for it (`phase-ast/src/types/mana.rs:976`; verified) | medium–high |
| Cat Collector | U | "Whenever you gain life for the first time during each of your turns, create a 1/1 white Cat" | Counts its own firings, not life-gain events: if you gained life earlier in your turn (before it entered), the next gain still makes a Cat. Under the rules it makes none that turn | `"constraint":{"type":"OncePerTurn"}` (spent by triggering: `triggers.rs` checks `triggers_fired_this_turn`) + `"condition":"DuringPlayersTurn"` | high (edge case; missed by the first pass, found on re-check) |
| Vanguard Seraph | C | "Whenever you gain life for the first time each turn, surveil 1" | Triggers on the first life gain *while it's on the battlefield*, so it can trigger when an earlier gain that turn already happened | `constraint: OncePerTurn` | low (edge case, surveil 1) |

About 30 other shapes looked suspicious and were cleared by reading the engine or a phase test, for example:
- Curator of Destinies' pile chooser;
- Soul-Shackled Zombie's and Lathril's "each opponent … you gain" split;
- Burst Lightning's kicked "instead";
- Liliana, Dreadhorde General's −9.

The reasons are in the findings files.

The two edge cases are one phase pattern: "for the first time each turn" is lowered to a once-per-turn limit on the trigger, which counts the trigger's own firings instead of asking whether the event already happened that turn. The fix belongs in the parser/engine pattern (every such card), not per card.

**The play check found refusals the audit couldn't see** (`ORI_CHECK.md`, play check, 600 games). The engine offers a cast and then refuses it: Divine Resilience 292 times and Midnight Snack 72 times, about 0.6 per game and in 3% of games. Their parses read correctly, so the bug is in casting or targeting, not in parsing. They go on the fix list.

So FDN's rules data is clean apart from these. Training on FDN so far was not distorted by misparses in any meaningful way.
