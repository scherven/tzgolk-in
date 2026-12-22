---
id: 2026-12-21-mtg-search-ahead
title: Search that stops four turns later and asks the value net, instead of playing to the end
area: mtg
kind: arena
status: running
started: 2026-12-21 21:40
ended:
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
- No phase-AI arm: mtg-play arenas can't seat phase, and rooms can't seat a searching net yet. c08 alone beats phase:hard 0.566 +-0.020.

## Decision rule
Set before the first game:
- `a4` at 0.55 or more: short playouts judged by the value net replace playouts to the end wherever search is used (teacher and play).
- `a4all` ahead of `a4` on the same deals by more than the paired interval: search every kind of decision, not just priority.
- `a4` below 0.52: keep playing to the end; the bank's picture does not carry over to games.
- In between: repeat with fresh deals before deciding.

## Results


## Verdict


## Next


## Sources
- Queue steps and logs `mtg/data.nosync/lab/queue/cpu/042-search-*`; per-game results `mtg/data.nosync/lab/search-ahead/*.jsonl`.
