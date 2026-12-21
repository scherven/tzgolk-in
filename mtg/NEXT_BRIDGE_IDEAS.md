# Ideas for the next bridge run

2026-12-21, after `BRIDGE_FINAL_REPORT.md`. Nothing here starts without approval.

## What the last run taught

| Finding | Consequence for the next run |
|---|---|
| Play PPO stopped improving at ~iteration 1,050; the last 20 h added nothing | Don't spend PC time on plain PPO past its plateau. The play layer needs a different engine. |
| CRN search (32 sims) over the same net gains +8–9 | There is a teacher stronger than the net. `play-expert` tests whether the net can absorb it. |
| Search is fair: it resamples the opponent's hand and library and shuffles its own library (`play.rs` `determinize`) | The +8 is real skill, not peeking, so it is safe to distil. |
| The drafter made one step (cycle 0), then was flat; the last two candidates were worse | The draft reward ran out, not the drafter. |
| The scorer beat a coin by only ~2.4 points once decks improved. Its learning curve was already flat (77k → 818k games: AUC 0.658 → 0.661) | More labels of the same kind won't help. It needs a different kind of label. |
| Draft cycles 1–8 used the Mac's time and changed nothing | Run draft cycles only when something upstream has moved. |
| The heuristic pod yardstick is close to saturating (0.892) | The next run needs yardsticks that stay hard: past agents, phase, all-net pods. |
| The PC went dark mid-run and never came back; the Mac's mirror saved the final eval | The PC must come back by itself after a reboot or power cut. |

## Ideas, most valuable first

### 1. Search-guided play as the play engine (depends on `play-expert`)

If `play-expert` gets ahead of c08 within 10 rounds, the next run's play layer is expert iteration instead of PPO.

Two additions over `play-expert`:
- **Value targets from search.** Train the value head toward the search's root value on searched rows, not only toward the game's final score. Search values carry less noise than one game's result, and a better value head makes the next search better. This is the AlphaZero loop, kept gentle with the KL anchor.
- **Scale the search as the net improves.** 32 sims now; raise it when the gain at 32 shrinks.

Cheap test first (Mac, ~3 h): a **sims ladder** on the final net (16 / 32 / 64 / 128 sims vs the net, CRN, 200 deals each).
- If the gain keeps growing with sims, expert iteration has room for many rounds.
- If it is flat after 32, the teacher is capped near +8, and the run should plan for one or two rounds of gain, not a long climb.

### 2. Find where the net is wrong, by decision type

`play-expert` records every searched decision where the search departs from the net (11% in the smoke test). Break those departures down:
- by decision kind: attack, block, cast, target, mulligan, pass priority;
- by turn and mana spent;
- by card.

The Aetherize-in-upkeep class of mistake should show up there by itself. This tells us which features or rules to fix, instead of guessing. Cost: an hour of analysis on the first round's data. It needs no new run.

### 3. Draft reward from card ablations, not deck scores

The scorer's problem is not too few labels. A whole-deck win/loss is mostly noise from the opponent's deck and the shuffle, and the scorer can't learn past that.

**Paired ablations** instead:
- Take a drafted deck and swap one card for the best pool alternative (or a basic land).
- Play both versions against the same opponents, deals and seeds (common random numbers).
- The result is that card's marginal value in that deck, under our player, with most of the noise cancelled.

Uses:
- **Scorer:** refit on ablation pairs (a pairwise loss), so it learns which cards matter in which decks.
- **Builder:** greedy build by ablation value becomes possible, and is a fair test of whether the S-greedy builder leaves value on the table.
- **card2vec:** this is the value signal the card2vec trial lacked. Per-card marginal values are what an embedding should predict.

Cheap test first (Mac, ~4 h):
- 200 decks × 5 swaps × 40 paired games.
- Measure the noise of one card's ablation value.
- Check whether a scorer fitted on ablations separates held-out decks better than 2.4 points.
- **Rule:** if it beats the current scorer by ≥ 2× on held-out paired games, the next draft layer trains on it; otherwise drop it.

### 4. Draft against itself, not only the heuristic

The drafter trained in pods of heuristic and pretrained seats, whose colours are predictable. It may have learned to read *them*, not drafting.

Next run's draft pods: several copies of the current drafter plus past drafters (a league), with the heuristic as a minority.

Cheap test first (Mac, ~1 h): the final drafter in pods with 1, 4 and 7 copies of itself, everything else heuristic.
- If its edge collapses as copies are added, colour contention is a real weakness, and league pods are worth it.

### 5. Event-driven cycles

Replace the fixed 8-hour cycle with triggers:
- **Draft cycle** only when the play net has moved by ≥ +3 points vs the net the scorer was fitted on (or when the ablation data has grown enough to refit).
- **Scorer refit** only after the play net changes.
- Otherwise the Mac helps play (search playouts are embarrassingly parallel; trainctl helpers already exist).

Last run, draft cycles 1–8 took most of the Mac's time for about two days and bought nothing.

### 6. Yardsticks that stay hard

- A **fixed league** for every gate: start, c02, c08, the expert-iteration nets as they land, phase:hard, phase noeffect. Report Elo, not only win rate vs one opponent.
- **CRN paired arenas everywhere.** The same deals and seeds for both sides cut noise enough to see 1–2 point steps with the games we already play. The last run's ±0.02 hid everything after cycle 2.
- **A frozen deal set** for the final evaluation, so runs compare like for like.
- Keep the heuristic pod number for continuity, but stop gating on it.

### 7. A DSK arm from day one

The roadmap's next gate is DSK. Add a zero-shot arm to every evaluation: the FDN agent drafting and playing DSK.
- It costs little.
- It gives the DSK stage a baseline before it starts.
- It shows whether search-guided training generalises better than PPO did.

### 8. Robustness

- **The PC must come back by itself.** Run the trainctl server as a Windows startup task, and turn off sleep while runs are active. This is a settings change on your PC: you would do it, or approve it.
- **Keep the Mac's mirror of every run.** It is the reason the final evaluation could run without the PC.

## A possible shape

| Phase | Where | Length | What |
|---|---|---|---|
| Now | PC | ~1–2 days | `play-expert` (set up; starts when the PC is back) |
| 0 | Mac, alongside | ~8 h | Sims ladder (1), departure breakdown (2), ablation pilot (3), self-pod test (4) |
| 1 | both | ~3 days | Play: expert iteration with search values, continuous on the PC with Mac helpers. Draft: event-driven, ablation-trained scorer, league pods. Gates: league Elo and CRN arenas; a DSK zero-shot arm. |

Each Phase 0 test has its rule written above. Its result decides whether that piece goes into Phase 1.

**The order matters:** play first. A stronger player makes deck differences matter more, so draft and scorer signals get stronger as play improves.
