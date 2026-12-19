# After the bridge run: a stronger, more guided heuristic

Written Fri 2026-12-18. Nothing here starts until the bridge run has finished
(Mon 2026-12-21). The human-reasoning survey this plan draws on is
`research/HUMAN_DRAFTING.md`.

## Why

- **Our heuristic (`room/src/heuristic.rs`) is a toy.**
  - Card value is power plus toughness per mana, keywords and rarity. It cannot tell removal from any other spell.
  - The builder takes the best colour pair and its 23 top cards. It has no curve, no creature count, no splash and no land-count logic.
  - Play scores each action on its own, with no lookahead, and treats every target as hostile.
- **Phase's own AI (`phase-ai`, about 215k lines) is much stronger, though the user rates it "fairly mediocre".** It already has:
  - search with determinization;
  - `deck_knowledge` (what is left in each library);
  - `reach` (lethal and outs);
  - 86 play policies;
  - `deck_profile`, `draft_eval` and `draft_profile`.
- **Decision:** start from phase's AI, not from scratch, and improve it where the measurements below show the biggest gaps.
- **Not yet built:** the room has no phase-AI agent (only `random`, `heuristic` and `net:`). Adding one is the first build.

## Walkthrough, Fri 18 Dec (one room, seed 20261218)

### Room A: draft and build

- **Setup:** seat 0 used the pretrained pick net, with the heuristic building and playing. The other 7 seats were heuristic.
- **The pick net drafts like a human.** Its picks follow 17Lands closely: black removal early, then Dimir.
- **Removal glut:** it took 4 Stab and 3 Eaten Alive. Humans would value the 3rd and 4th cheap removal spell less than a creature. Eaten Alive needs a creature to sacrifice, which is especially bad with this deck's 10 creatures.
- **The heuristic builder ruined the deck:**
  - **Creatures:** 10 of 23 spells. Human decks run about 15–16.
  - **Curve:** one 2-drop, against about 6.6 in human decks. The deck's curve by mana value 1–7 was 9/1/4/5/2/1/1.
  - **Bad cards in, good cards out:** it played Painful Quandary (17Lands GIH WR 44.8%) and Extravagant Replication (52.0%). It left two Burglar Rats (2-drop creatures, 56.3%) and Vengeful Bloodwitch in the sideboard.
  - **Mana:** it ran 4 Islands for 5 blue cards, and left Dismal Backwater and both Evolving Wilds in the sideboard.
- **Result:** 0–3.
- **Root cause:** `card_value` gives every non-creature spell a flat 1.3+, which beats a small creature. The builder has no role quotas.

### Room B: play

- **Setup:** seat 0 used the play net (`play-accepted-c00`) with the heuristic drafting and building. It went 2–1.
- **The loss:** UR deck, on the draw. It kept 2 lands and 5 spells and never drew a third land. That much is bad luck, but the net made it worse:
  - **Passed instead of deploying.** Twice, with exactly 2 lands, under attack and with an empty board, it passed its main phase holding Axgard Cavalry (1R, castable). Pass had about 0.7 probability.
  - **Bad attack.** It attacked a 1/1 Fanatical Firebrand into an untapped, bigger Nessian Hornbeetle and lost it. It never used the Firebrand's ping.
  - **Wasted body.** It blocked with Heartfire Immolator and lost it, without using its sacrifice-to-deal-damage ability.
- **Across all 3 games:** in its own main phase with a castable spell and an empty stack, it passed 6 times out of 30. Some passes may be holding up instants; the two Cavalry passes are clear errors.
- **Lessons for the plan:**
  - Deck construction is the biggest and cheapest gap (Experiment 1).
  - The play net still makes tempo blunders that a one-line rule fixes ("develop the board when behind"). Rules like that belong in priors or search guidance (see "How guidance combines with learning"), not hand-play.

Tools used: `room run --trace` with the `mtg` binary. The two printing scripts were throwaway, in the session's scratchpad.
- **Binary note:** the `iter` binary from 18 Dec splits `net:` specs only on commas, so `pick=…+play=…` in one seat needs a rebuild.

## Experiments (in order)

**Standing rule (user, 18 Dec): phase's AI is a baseline in every test.** Every
experiment below, and every later play, draft or build comparison, includes a
phase-AI arm alongside our own. For play tests it is the `phase:<difficulty>`
agent. For build tests it is phase's deck-profile builder. For draft tests it is
phase's `draft_eval`/`draft_profile` drafter. If phase has no component for a
step, the phase arm uses phase's AI for the steps it does have, and the report
says so. This makes the room's `phase` agent the first build (Exp 0).

Measurement rules for every experiment:
- fixed pools and deals;
- paired games with seats swapped and the same shuffles;
- 95% confidence intervals.
At FDN win rates, ±1.3 points needs about 6k unpaired games per arm. Pairing roughly halves that.

### Exp 0: where we stand (cheap)

- Add a `phase:<difficulty>` agent to the room. This needs one build.
- Run, on the same decks:
  - our play net vs phase;
  - our heuristic vs phase;
  - phase vs phase at each difficulty.
- Phase's `phase-fair` mode reads the opponent's real decklist. That is a small leak, acceptable for a benchmark.
- This decides whether phase's AI becomes the teacher, the opponent and the starting point.

### Exp 1: the deckbuilding gap (cheap, probably the biggest lever)

- **Setup:** same pools, same play net; only the builder changes. Builders:
  1. our builder;
  2. our builder plus quotas: 15–17 creatures, at least 5 two-drops, removal kept, lands from the curve (16 or 17), duals and Evolving Wilds counted as sources, a splash only with at least 3 sources;
  3. phase's deck-profile builder, if it has one;
  4. **the human's own build of the same pool**, from 17Lands deck and sideboard columns. This is the upper bound.
- **Reading the result:** compare the gap between 1 and 4 with how much of it 2 closes.
- 17Lands data is used here for measurement only; nothing trains on it ("no manual pull toward human data yet").

### Exp 2: which card-quality signals carry information (offline, minutes)

- **Tags:** tag every FDN card from phase's parsed abilities:
  - bomb;
  - removal: destroy, exile, damage to a creature, fight, −X/−X, bounce;
  - evasion: flying, menace, can't be blocked;
  - aggro: cheap and efficient;
  - dud.
  This is BREAD.
- **Ranking test:** compare each against 17Lands GIH WR on the training split, by rank correlation:
  - `card_value`;
  - `card_value` plus the tags;
  - S's learned weights;
  - phase's `evaluate_draft_card`.
- **Also test diminishing returns:** does the value of the n-th removal spell or the n-th creature in a deck fall off? The 17Lands deck data answers this directly.

### Exp 3: drafting components (games)

- Baselines: our heuristic drafter, the pick net and phase's drafter.
- Fix the builder at the winner of Exp 1, then add one drafter feature at a time:
  - lane reading (we have `infer_others`);
  - curve and role needs;
  - splash-worthiness;
  - removal with diminishing returns;
  - creature-count pressure late in the draft.
- **Scoring:** S, plus real games. One drafter per arm; the rest of the pod stays fixed.

### Exp 4: play components (ablation inside phase's AI)

- Switch on or off:
  - `deck_knowledge` / card memory;
  - determinization;
  - `reach` / outs;
  - selected policies;
  - search depth.
- Each arm is a paired match against the full version. Our play net is measured against the same phase versions.
- **New pieces phase lacks:**
  - **Playing around the format.** Estimate the chance the opponent holds a trick or removal. Inputs: their open mana, the set's card pool, what they've shown and what they've passed. Use it in attacks and blocks.
  - **Playing to your outs.** Count outs in your own library, then choose to keep them live, stall, or race. This is partly a search-horizon problem.
  - **Tempo prior.** Develop the board when behind on board. This is the Room B blunder.

## How guidance combines with learning

Hand rules plateau, so they are scaffolding. There are three ways to plug them in, from cheapest to strongest:
1. **Opponent and teacher.** A stronger heuristic opponent, and imitation warm starts.
2. **Features and priors.** Heuristic scores and tags go in as net inputs; `score_actions` is already one. The net learns the residual.
3. **Search.** Heuristic priors and leaf evaluation inside search, with the net improving the evaluation. This is where outs and playing around tricks pay off. Draft search was already worth about 10 points over the pretrained drafter, even without the leak.

## Also

- **Mulligans and play/draw.** Cheap to get right.
- **Parser-derived tags generalise to new sets** better than per-card weights, which matters for the leave-one-set-out stage.
