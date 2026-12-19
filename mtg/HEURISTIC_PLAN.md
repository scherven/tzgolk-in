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
- **Built 18 Dec:** the room's `phase` agent (`room/src/phase_agent.rs`); see the review below.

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

## Phase's drafter reviewed, Fri 18 Dec (10 all-phase rooms plus mixed pods)

- **What phase's drafter is.**
  - Picks: phase's `draft-wasm` bot. The score is phase's card evaluator, plus a rarity prior, plus a colour bonus (+4 for on-colour cards once it has 3+ picks), plus a curve bonus (+2 for mana value 2–3 early on).
  - Set profiles exist only for the Mirrodin and Kamigawa blocks, so FDN gets the generic formula.
  - Builds: phase's `suggest_deck`.
- **Where to run it.** Our room now seats it as `phase[:difficulty][:play[=K]]` (`room/src/phase_agent.rs`):
  - the pick rule is ported (about 40 lines, since phase's version is private);
  - the deck suggester is compiled straight from phase's source file;
  - `play` adds phase's search AI. That AI sees all hidden cards; every phase preset ships that way.
- **Speed.** About 12 s per room when phase plays all 8 seats. Before the thread-stack fix in `room/src/cli.rs`, a mixed pod crashed with a stack overflow; until the next build, run with `RUST_MIN_STACK=268435456`.

### Results (seed 4242, FDN)

| Pod | Phase match win rate | Note |
|---|---|---|
| 4 phase vs 4 heuristic, everyone plays with our heuristic (40 rooms, 478 matches) | **47.3%** (±4.5) | Draft and build only |
| 4 phase (also playing, with perfect information) vs 4 heuristic (10 rooms, 120 matches) | **58.3%** (±9) | Draft, build and play |

So phase's drafting and building are no better than our toy heuristic. Its edge comes from play, and that play sees the opponent's hidden cards.

### Strengths

- **Better curves:**
  - 2-drops: 6.5–6.9 per deck, against 4.8–5.0 for our heuristic and 6.6 for humans.
  - Cards costing 6 or more: 1.3 per deck, against 2.0 for our heuristic.
- **More creatures than our earlier pick-net deck,** and it plays dual lands: about 1.5 nonbasic lands per deck.
- **Higher mean 17Lands GIH WR of the deck:** 0.547 against 0.540. This did not turn into wins, a reminder that GIH WR is a biased yardstick.

### Weaknesses

- **Broken splashes, the biggest single flaw.**
  - 127 of 160 decks play one or more off-colour cards, mostly gold cards such as Empyrean Eagle, Alesha or Muldrotha.
  - Each splash colour gets just **one basic**, sometimes for three splash colours at once. Karsten's guideline is about 3 sources per splash colour.
  - Phase's splash decks won 47.8%, and its two-colour decks won 45.5% (33 decks, noisy). The splash rule needs a fix, but it is not the whole story.
- **Undervalues cheap removal and cheap spells.**
  - Its average pick number for Stab (17Lands GIH WR 57.9%) is 12.1, for Burst Lightning (57.9%) 8.9, for Abrade 8.8, and for Fleeting Flight 12.3.
  - The cause: its curve bonus gives mana value 1 nothing, while 2–3 get +2.
- **Overvalues splashy or expensive cards:**
  - Seismic Rupture (50.1%) at average pick 1.1;
  - An Offer You Can't Refuse (48.1%) at 2.7;
  - Reclamation Sage (49.6%) at 2.3;
  - Juggernaut (48.6%) at 4.7.
- **Agreement with 17Lands is no better than our heuristic.**
  - Picks 1–5 of pack 1: it took the pack's highest-GIH card 17–18% of the time, the same as our heuristic.
  - Later picks: it took the highest-GIH card in its final colours 33–39% of the time, against 32–40% for our heuristic.
- **Weak cards stay in the main deck.** About 8 on-colour sideboard cards per deck beat its worst main-deck spell by 2+ points of GIH WR. Our heuristic leaves about 7.5.

### Consequences for the plan

- **Phase's drafter and builder are baselines only, not foundations.** Phase's play AI is the part worth starting from, and it needs a fair version: Exp 0 measures it with `play=K` determinization.
- **Exp 1 builder fixes, ranked:**
  1. Karsten source counts as a hard rule (no splash under 3 sources);
  2. removal valued with diminishing returns;
  3. creature and 2-drop quotas;
  4. land count from the curve.

## What strong humans think about (summary of `research/HUMAN_DRAFTING.md`)

### Drafting

- **BREAD is a beginners' tool.** Experts think in terms of:
  - the quadrants: how good a card is when developing, at parity, ahead and behind;
  - cards that affect the board;
  - the best cohesive deck, not the best single cards.
- **Pick structure:**
  - raw power for about 8 picks;
  - picks 5–8 of pack 1 are where skill shows most;
  - firm up colours early in pack 2;
  - curve and fixing late.
- **Signals:**
  - repeated late good cards, not one;
  - the wheel is hard evidence of what others took;
  - the colour open in pack 1 should be open in pack 3.
- **In our self-play, the other seats' ratings are known,** so how open a colour is can be computed exactly, and hate-picks matter because the opponents are the pod.

### Building

- **Creatures:** 15–17.
- **Creature curve by mana value:**

  | 1 | 2 | 3 | 4 | 5 | 6+ |
  |---|---|---|---|---|---|
  | 0–2 | 4–6 | 3–5 | 2–4 | 1–3 | 0–2 |

  Plus about 2 tricks.
- **Lands:** 16 by default, 17 for decks that need 5–6 mana. On 17Lands, 16 lands won about 1 point more than 17. That is disputed: it may reflect who plays 16, or Arena's hand smoothing.
- **Karsten source counts:**
  - 9 for a 1- or 2-drop with one coloured pip;
  - 14 for a 2-drop with two pips;
  - never fewer than 8 for a main colour.
- **Splash:** about 3 sources for at most 2 cards, single-pip only, and not in aggro.
- **FDN:**
  - 3-colour decks won 45–51%, against 52–56% for two colours;
  - mono-White won 59.8%.

### Playing

- **Mulligans:** on Arena, a first mulligan costs about 12 points of win rate (7 cards win 59.4% on the play, 6 cards about 46%).
- **Play first:** worth about 3 points.
- **Reid Duke's combat rules:**
  - attack boldly early;
  - block an equal attacker;
  - don't plan around a trick into open mana.
- **Reid Duke's four removal questions:**
  1. Could they save it?
  2. Is there extra value to wait for?
  3. Is this a good use of mana now?
  4. Does holding up mana tax them?
- **Read their hand** from the format's tricks, their open mana and the plays they skipped.
- **Clocks and position:**
  - compare clocks every turn to decide who is the beatdown;
  - stabilise, then turn the corner;
  - when behind, seek variance and play to your outs;
  - when ahead, simplify and deny their outs.

### Where bots fall short

- **Imitation drafters** match humans only about 40% of the time mid-pack.
- **Forge's AI** judges combat one creature at a time.
- **Bots trained on win-rate data inherit its biases:**
  - GIH WR favours cards from long games;
  - aggressive filler looks better than it is because good decks play it;
  - gold cards look strong because they only appear in their own archetype.

**The research's top heuristics, in priority order:**
1. two colours (no 3-colour without fixing);
2. Karsten counts as hard rules;
3. lands from the curve, with 16 as the default;
4. curve and creature quotas during the draft as well as at the build;
5. the removal-timing questions;
6. modelling tricks from the format's card list;
7. clock-based role choice.

The research file maps each of these to an A/B test.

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

- The room's `phase` agent exists (18 Dec). Its play arm needs a fair version: `play=K` (determinization) as well as the shipped perfect-information search.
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
