# Where our search and training don't fit Magic

2026-12-22, on the PC. This follows `reports/play-expert audit 2026-12-21.md` and doesn't repeat the Mac's `mtg/NEXT_BRIDGE_REPORT.md`. That report already covers cut-down combat, fight inputs, noisy PPO updates, the heuristic score as an input, and search that knows the opponent's deck. "Measured" below means measured tonight on the PC, on play-expert's r011 net and games. Anything else is reasoning, or the Mac's numbers, and is marked as such.

## Short answer

Yes. The search is a general-purpose board-game search (Gumbel root search, written first for Brass), and most of its choices don't suit Magic:

1. It judges a move by **playing imagined games to the very end**, and Magic games are too chaotic for that to say much about a single move.
2. The obvious alternative, stopping a few turns ahead and asking the net's **win estimate**, needs an estimate that knows Magic. Ours is barely better than counting life, cards, lands and creature stats.
3. It compares **single micro-steps** (cast this, play that land), while the net finishes the rest of the turn. A Magic player plans the whole turn.
4. It spends the **same effort on every decision**, picked at random. Most of a game's decisions are trivial, and a few decide it.
5. It **reads nothing from the opponent's play**: their hand is dealt at random from their deck.
6. Its imagined **opponent is our own net, playing deterministically**, so search can exploit an opponent that doesn't exist.

Training has the matching problems. The only reward is win or lose at the end of a long, luck-heavy game. The win estimate that should cut that noise is weak. And the way moves are split into small steps hides what a move does.

## Search

### 1. Playing to the end is mostly noise for one move

- **Measured:** search repeated the same choice in only 28% of the positions where it disagreed with the net (play-expert audit).
- With k=4 and 32 simulations, each finalist gets 12 games. One game flipping out of 12 is enough to make search near-certain.
- **Why Magic makes this worse than board games:** a small difference early changes every draw and attack that follows. That's why two otherwise equal moves end up in different games. A human doesn't ask "will this land win me the game"; they ask how the next few turns look.

**Measured: the next few turns are a cleaner signal than the result.** This compares the net's own win estimate for the same player in the same game:

| game turns | estimate now vs estimate 2 own turns later | estimate now vs final result | estimate 2 turns later vs final result |
|---|---|---|---|
| 1â€“4 | 0.44 | 0.23 | 0.44 |
| 5â€“8 | 0.58 | 0.43 | 0.64 |
| 9â€“12 | 0.63 | 0.54 | 0.72 |
| 13â€“16 | 0.58 | 0.48 | 0.72 |

(Correlations; 500 games of r011 at sampling temperature 1.)

- The position two turns from now predicts the present far better than the final result does. So a target "how do things stand in two turns" is much less noisy than "who won".
- The search code already supports this: `turns=N`, or `ahead=N` game turns, then the value head.
- The Mac measured `ahead=4` at 0.545 Â± 0.048 against the plain net. That's smaller than the full-depth result. That run's settings aren't in the report, so whether its search also saw the opponent's deck is unclear.

### 2. A short horizon needs an evaluation that knows Magic, and ours doesn't (yet)

I compared the net's win estimate (value head, r011) with a linear count fitted on half the games and tested on the other half. The count uses six numbers, each as mine minus theirs: life, cards in hand, lands, creatures, total power and total toughness.

| game turns | net's estimate: explained variance / correct side | six-number count: explained variance / correct side |
|---|---|---|
| 1â€“4 | 0.05 / 60% | 0.00 / 52% |
| 5â€“8 | 0.19 / 69% | 0.12 / 63% |
| 9â€“12 | 0.41 / 79% | 0.36 / 79% |
| 13â€“16 | 0.50 / 83% | 0.49 / 83% |
| 17â€“22 | 0.52 / 85% | 0.53 / 89% |

(Measured, 39,000 decisions. For the count, a turn-range fit tested on held-out games.)

- After turn 8 the net's estimate is no better than counting material. It knows a little more early on, probably which cards and decks are good.
- It doesn't value what a player would see: flying damage against no fliers, a lethal attack next turn, a removal spell in hand against their best creature, or being mana-screwed with a strong hand.
- So a short-horizon search on today's value head would mostly maximise the material count two turns out. That's better than a coin flip at the end, but it isn't Magic judgement.
- The Mac's finding (77% â†’ 48% without the heuristic's per-move score) says the same: the net leans on an outside judge.

### 3. Search compares first steps; Magic is played in turns

- Search draws k candidates for the current micro-decision and plays the rest with the net's top choices.
- Within a turn, "play the land now" and "play it after combat" lead to the same position once the net plays the land later, so search can't tell them apart.
  - **Measured:** search's land departures went both ways and none repeated.
- "Cast it, then cancel when the targets are bad" returns to the same position, so search sees nothing wrong.
  - **Measured:** 26% of casts are taken back.
- What does matter is the order and combination over a turn: attack first and then cast, or hold up the trick, and with which creatures. Picking one micro-step with the rest left to the net can't find a plan the net wouldn't make itself.
- **Fit for Magic:** search over turn plans. At the start of the main phase, enumerate a few whole-turn lines: which land, which spells in which order, which attackers. Take them from the net's top sequences plus phase's own AI plan, and judge each line a turn or two later.

### 4. Effort goes to random decisions, not to the ones that matter

**Measured** over 720 traced games (pods, r011 vs c08):

- A game has about **373 decisions**. **75%** of them are forced, with one legal move.
- About **15 per game** are near-certain (â‰¥ 99% for the net), and another 15 are leaning (90â€“99%).
- About **46 per game** are open choices, with the net below 90% sure. By kind: priority about 31, attacks 4, targets 3, blocks 2.5, and the rest are mulligans, modes, surveil and discards.

play-expert searched a random 10% of priority decisions, whatever the stakes, and the arena search used 32 simulations everywhere. A human spends their thinking on the combat that decides the race and on the removal target, not on whether to pass in upkeep.

**Fit for Magic:** search only open decisions (the net below 90%, or its estimate moving a lot across the top moves). Give them many more simulations, and give near-certain ones none. At about 46 open decisions a game, this costs far less than searching everything.

### 5. Hidden information: no reading of the opponent

- `determinize` deals the opponent a uniformly random hand from their deck: the real deck list, or the `MTG_GUESS_DECKS` guess the Mac added.
- Nothing about what they've done shifts that. An opponent who left 2 mana open and didn't block is as likely to hold a land as a combat trick.
- That is exactly the information a human uses to play around tricks, and it matters most in combat, where the crack-back mistakes were.
- **Fit for Magic:** weight the imagined hands by how likely the opponent's past moves were under them. That is the net's own policy probability for what the opponent did, given that hand. This is standard "belief" weighting; it costs a forward pass per imagined world per recent opponent move.

### 6. The imagined opponent is our own net, playing its top choice

- The opponent inside search always plays the net's single top move.
- Search therefore assumes it knows exactly how the opponent responds, and the Brass notes in `selfplay/src/search.rs` say how much that inflates gains: "evaluate search against a different opponent".
- Against c08, a close cousin, this mostly holds. Against people it won't.
- **Fit for Magic:** sample the opponent's moves (temperature about 1) inside the imagined games, or mix in phase's AI as the opponent.

### 7. Copying search into the net (measured in the play-expert audit)

Hard 99% targets on 1-in-12 flips trained the net mostly on noise. The Mac's literature review found eight groups that tried copying search in similar games, and none kept a gain. Fixing points 1â€“4 is a precondition for any copying, not something to tune around.

## Training

### A. The only reward is win or lose, at the end

- PPO rewards the final result (Â±1) at each seat's last decision, with Î³ = 1 and GAE Î» = 0.8 (`bridge-play/config.json`).
- A game holds about 46 open choices between the two players, inside a lot of luck: draws, the opponent's hand.
- The critic that should cut the noise is the hidden-information value head, which sees the opponent's hand. The public win estimate is the one in section 2.
- The Mac measured the result: later updates were mostly noise (âˆ’0.2 Â± 0.2 on fresh games).
- **Fit for Magic:**
  - **Short-horizon value targets:** train the win estimate on its own estimate 2 own turns later (TD), plus the final result. Measured above: that target is much more predictable than the result.
  - **Auxiliary predictions players actually track:** my and their life, cards in hand and board in 1 and 2 turns, and "do I die next turn". These are cheap, dense and not luck-dominated, and they teach the trunk combat arithmetic.
  - **Reward shaping by a Magic evaluation:** `ppo.py` already has potential-based shaping (`--shape`), which doesn't change the best policy, but no run has used it. A good potential would be the short-horizon estimate.

### B. Inputs: what the net is told

**Has** (`play.rs`):
- life, zone sizes, lands and untapped mana by colour;
- creature totals and up to 12 creatures each with P/T and keywords;
- the stack;
- its library by deduction, and opponent cards it has seen;
- now, in play-steps, the outcomes of each fight.

**Lacks** (reasoning):
- **Threat and clock:** their potential damage next turn against my life and untapped blockers, flying power against my reach and fliers, and turns-to-kill for each side. The Mac's new combat facts cover part of this for the attack being considered, not the whole race.
- **What the opponent might hold:** open mana on their side during my turn, and cards in hand by colour, given what they've revealed.
- **What I can still do this turn:** castable spells after this move, and mana left. This is what makes "cast, then cancel" and "skip the land" visible.

### C. Actions split into steps that hide their meaning

- "Cast X" is chosen before the targets are shown, hence the 26% take-backs.
- The Mac's figures: 1 in 10 spells and 1 in 3 abilities are taken back, which is 7% of all decisions.
- **Fit for Magic:** offer "cast X at target Y" as one move when targets are few, or give the cast move a feature for the best target's outcome (does it kill, what dies).

### D. Who it plays against

Self-play against itself and past nets, on decks from our drafter and one human deck file that never updated (the Mac found this). Its view of "good play" is shaped by opponents that share its habits, such as attacking into a counterattack. The Mac plans phase's AI and the heuristic as fixed opponents; that should be in every run's evaluation.

## What I'd try, in order, with what I expect

| # | Change | Cost | What I expect |
|---|---|---|---|
| 1 | Short-horizon value target (TD to 2 own turns ahead) plus auxiliary life/board/"die next turn" predictions, trained on existing games | a few hours of Python, then an offline test | The win estimate clearly beats the six-number count after turn 8 (today they tie). That is the go/no-go for everything short-horizon. If it doesn't, the inputs (B) are the bottleneck. |
| 2 | Stakes-aware search: only open decisions, 128+ simulations each, at a 2-own-turn horizon on the improved estimate | Rust: a few lines in `runner.rs`/`search.rs` (threshold option) | Search repeatability well above 28% (my guess: 50â€“70% on the open decisions), with the cost per game roughly unchanged. Strength at play time at least the current search's. |
| 3 | Threat/clock and "can still cast" inputs | Rust encoder change, needs a fresh net or warm start | Fewer crack-back losses and take-backs. I'd expect a few points against c08 on its own; more valuable as input to 1 and 2. |
| 4 | Opponent hand weighted by their past moves | Rust in `determinize`, moderate | Better play around tricks in combat. Hard to measure until 1â€“3 exist; small on its own. |
| 5 | Turn-plan search (whole-turn lines) | larger Rust project | The biggest structural fix for land order, cast order and attack plans; worth doing only once 1â€“2 give a trustworthy evaluation. |
| 6 | Only then, copying search into the net again, with soft targets on repeatable decisions | Python, exists in parts | A real gain becomes possible once targets repeat; today it can't. |

Every search number above needs re-checking with `MTG_GUESS_DECKS`, because search that sees the opponent's deck overstates the gain; the Mac has that test running. The PC is running `play-steps` (started from trainctl at 23:58), so I ran no new arena or search jobs tonight. Items 1 and 2 need about an hour of PC time each once it's free.
