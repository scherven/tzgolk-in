---
id: 2026-12-21-mtg-search-ahead
title: Search that stops four turns later and asks the value net, instead of playing to the end
area: mtg
kind: arena
status: stopped
started: 2026-12-21 21:31
ended: 2026-12-22 00:29
machine: mac
asked_by: user
recorded: live
related: [2026-12-21-mtg-lab-decision-bank, 2026-12-21-mtg-search-play-crn, 2026-12-20-mtg-search-play-horizon, 2026-12-21-mtg-play-expert, 2026-12-21-mtg-next-bridge-phase0]
---

## Question
Part of "is it possible to speed up any more parts of the process? ... or is a paradigm shift needed?" (user, 2026-12-21 18:06). Search with
playouts to the end is worth about +9 points over the net alone, but costs 25-60 s a game, so as a teacher (play-expert) it is slow and noisy.
In the decision bank, playouts that stop at the mover's first decision 4 game turns later and take the value net's word had 2.3 times less noise
per world and ranked moves as well. Does that hold in games, and does it pay to search attacks, blocks and targets too?

## Setup
- Code: commit 109a48f (`ahead=N` in `selfplay/src/search.rs`), binary `mtg/data.nosync/lab/bin/mtg-play11` (9d5e774, phase 996879e820).
- Arms, each against c08 (`runs/bridge-play/nets/i01960`, likeliest move), 400 deals (800 games) in four pieces, seeds 9300-9303, the final
  drafter's decks, CPU lane steps `042-search-*`:
  - `a4`: `search:c08@sims=16,k=4,ahead=4,same=1,cs=1,pick=visited` (priority decisions only);
  - `a4all`: the same with `all=1` (every kind of decision).
- Why these settings: replaying search rules on the first bank (`mtg/tools/bank_rules.py`, 44 priority decisions, far too few to settle
  anything), judging 4 turns ahead gained +0.8 to +1.4 points per decision against +0.7 to the end, more with more weight on the playouts
  (cs 1 or higher), and 16 playouts did as well as 32. `pick=visited` drops the random term from the final choice: playing c08 with random
  choices costs 3.4 points (0.466 +-0.011, 3,000 games).
- Reference on the same first 100 deals: to the end, 32 playouts, 0.580 (phase0; under investigation there, see that record) and +9 points
  pooled over 400 games against an older net (search-play-crn).
- Added 2026-12-21 22:08, before the first game of any arm: in all search so far the searcher knew the opponent's exact decklist, since phase's
  resampling deals from it. New option `MTG_GUESS_DECKS=300` (`mtg/ai/src/guess.rs`): the hidden cards come from a guess, the deck out of 300
  drawn from the bank (never the real one) that shares the most cards with what has been seen, with the missing seen cards put in.
  - `a4guess`: `a4` with `MTG_GUESS_DECKS=300`, same deals.
  - Imagined worlds now also get their own random stream (before: the real game's; no effect on Foundations cards).
- phase-AI baseline, also new (`bot:phase`: phase's AI at "hard" plays a seat inside the arena, hidden cards resampled before each decision; its 1.5 s
  clock is replaced by a limit of 60 s with its lookahead over whole turns off, as under the clock in rooms): `phase-c08` is c08 against it, `phase-a4guess` the fair search against it, on the same deals. In rooms c08 beats it 0.566 +-0.020.
- Binary for all arms: the first build with these options (mtg-play12 = 7b57aa5 on phase 996879e820), not mtg-play11. From the second step on
  mtg-play13 (3697470), which only adds `--resume` and writes each game as it ends.
- Moved 22:22 from the CPU lane to a run of its own, `mtg/data.nosync/runs/search-arenas` (`code/make_run.py`), with its own copy of the nets
  and of the Dec-16 card data, in rounds of 100 deals per arm. Added arms: `a4allguess`, `phase-a4guess`.
- `code/arena_rates.py` reads the results: win rate over deals and paired differences between arms.

## Decision rule
Set before the first game:
- `a4` at 0.55 or more: short playouts judged by the value net replace playouts to the end wherever search is used (teacher and play).
- `a4all` ahead of `a4` on the same deals by more than the paired interval: search every kind of decision, not just priority.
- `a4` below 0.52: keep playing to the end; the bank's picture does not carry over to games.
- In between: repeat with fresh deals before deciding.
- (added 22:08, before the first game) `a4guess` at 0.55 or more: search is worth having in real play. If it is behind `a4` by more than the paired
  interval, every earlier search gain is reported as an upper bound.
- (added 22:08) `phase-c08` should land within 4 points of the rooms' 0.566. If not, `bot:phase` is not the same player and its arms don't count
  until that is explained.

## Results
**phase's AI inside the arena** (22:16, before the search arms; seed 9300, 200 deals, 400 games): c08 beats `bot:phase` **0.593 +-0.039**. Rooms
gave 0.566 +-0.020, so the rule is met (within 4 points) and `bot:phase` counts as phase's AI. A first build without any time limit let phase also
simulate whole turns ahead, which it never does in rooms: the same 400 results for 18% more CPU.

**Do the imagined worlds hide what they should?** (ignored test `imagined_worlds_keep_what_is_seen_and_deal_the_rest_anew`, 137 worlds) Every
seen card stays. Of the opponent's hidden cards 100% come from their real deck with phase's own resampling, 42% with `MTG_GUESS_DECKS=300`.

| Arm (deals) | Win rate against c08 | CPU per game |
|---|---|---|
| `a4` (100) | 0.545 +-0.048 | 29 s |

- Queue stopped on 2026-12-22 at 00:29 on the user's word; unfinished steps wait in their queues and resume from their files.

## Verdict


## Next
**Dropped on 2026-12-22.** The user replaced the joint draft, build and play plan with "play first, alone": a floor of basic rules, and the net only at
decisions that matter. Only 100 deals of one arm were played. Search comes after the floor of rules in the new plan, so the job `search-arenas` is kept, not started; its nets would be replaced first.



## Sources
- Queue steps and logs `mtg/data.nosync/lab/queue/cpu/042-search-*`; per-game results `mtg/data.nosync/lab/search-ahead/*.jsonl`.
