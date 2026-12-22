---
id: 2026-12-21-mtg-play-steps
title: Play PPO with stepwise combat (one attacker/blocker at a time), from averaged weights
area: mtg
kind: run
status: stopped
started: 2026-12-21 20:18
ended: 2026-12-22 00:29
machine: both
asked_by: user
recorded: reconstructed (run folder, commit, other session's transcript); status as of 2026-12-21 20:47
related: [2026-12-18-mtg-bridge-run, 2026-12-21-mtg-play-expert]
---

## Question
Does play PPO improve past the bridge plateau when combat is declared one creature at a time, with what each fight comes to as inputs, starting from averaged late bridge-play weights? Started by the separate "lab" session working on the user's request: "can we try bigger nets, more training, etc or is a paradigm shift needed? have agents (and yourself) think on this and run experiments" (18:06).

## Setup
- Code: commit 8f6bbd0 ("combat declared one creature at a time, with what each fight comes to as inputs"; `ppo.py --mode 1`, `--avg`), `mtg/tools/combat_start.py` (converts the averaged net: D_OBS 448 → 576, D_ACT 72 → 104). Binary `mtg/target.nosync/iter/mtg-play` (iter profile).
- Command (from the transcript):
  `trainctl.py new play-steps -- --bin mtg/target.nosync/iter/mtg-play --players 2 --games 1000 --iters 100000 --init mtg/data.nosync/lab/nets/steps-start.state.pt --mode 1 --lr 3e-4 --gae 0.85 --value-window 20 --value-holdout 0.1 --value-detach --critic-dense 64 --avg 50 --eval-every 25 --eval-deals 400 --eval-vs net:<c08> --threads 8 --lanes 64 --seed 21`
- Init `lab/nets/steps-start.state.pt` = average of bridge-play i1060–i1960 converted for stepwise combat. Decks: final drafter's. Config `results/run-config.json`, log `results/log.jsonl`.
- Start check (700 deals vs c08): raw average 0.477 ±0.019, converted 0.487 ±0.020, converted argmax 0.496 ±0.018.

- Stopped at iteration 19 (20:55, to free memory for a compile), resumed 21:20 with a new binary: commit 9d5e774 (damage splits over
  several blockers, targets and fights described by outcome), built by `code/sync.sh` + `code/relink.py` against phase 996879e820.
  From iteration 300 the learning rate falls from 3e-4 to 3e-5 over 400 iterations; the run ends by itself at 750 (settings from
  the PPO noise study, provisional).
- Paused at iteration 34 (21:34, for memory). From then on it runs as a step of the job `night`, through `mtg/tools/run_step.py`,
  which keeps its own program (`trainctl.py start` would take the newest build, which has engine 0.149). `MTG_PHASE` names a copy of the
  card data of Dec 16 (`lab/phase-data-1216`), because the other session made new card data at 23:02. Both give the same game description.
- Moved to the PC on 12-21 at 23:59, from iteration 34, with `trainctl.py switch` (24 s an iteration there). `MTG_PHASE` was taken out of
  `env.json`, so it uses the PC's build of phase b0bbee8ebc (0.149) and the card data of 23:02; the 0.149 program can't read the Dec 16
  data. **So the engine changed at iteration 35.** The game description (`spec`) is identical. The card table differs in 17 of 5,382 text
  inputs, on 4 of the 288 cards plus the average row. The PC's table was compared with that of the new Mac build: identical. The value window started empty.
- Stopped cleanly at iteration 88 on 12-22 at 00:22, by a stop request on the PC that this session did not make. The user
  decided to leave it stopped; `play-steps-verdict` was stopped too. Both go on from their files when started again.
- The verdict games run on the PC as the job `play-steps-verdict` (`code/verdict.py --job`), which waits for the last iteration; same engine as
  the training since iteration 35. Tried on the Mac with 2 to 4 deals per arena.
- The verdict games are written down in `code/verdict.py`: average of the nets from iteration 550 on; 2,000 deals each against c08 and
  `avg-1060-1960`; 400 against `bot:phase` and 1,000 against `bot:heuristic`, where c08 gets the same deals.

## Decision rule
Set 2026-12-21 21:20, before the first eval (iteration 25). The candidate is the average of the last 200+ saved nets
(`mtg/tools/avg_nets.py`), always judged over 2,000+ deals; the automatic 400-deal evals (+-2.5 points) only show the trend.
- Averaged net vs c08 at or above 0.55 by iteration 750: full combat is worth training for; replay the 6,400 judge decks with it,
  refit the deck scorer and make it the start net of the next run.
- 0.52 to 0.55: compare with `avg-1060-1960` (0.525 vs c08), which costs nothing. Only a gain over that net counts as combat's.
- Below 0.52 after cooling: full combat does not pay at this budget; keep stepwise mode for correctness, not for strength.
- Also play it against phase:hard (rooms) and the heuristic bot before calling it stronger.

## Results
- Iteration 25, average of the run so far: **0.534 ±0.023 against c08** (400 deals; the converted start net had 0.487 ±0.020), and
  0.509 ±0.020 against its own iteration 10.
- Training looks steady over iterations 1 to 34: entropy 0.37 to 0.39, KL 0.019 to 0.024, held-out critic 0.29 to 0.49 (noisy, 100 games).
- About 25 s an iteration when it has the Mac to itself, 60 to 100 s next to other work.

## Verdict
Too early to say.

## Next
**Dropped on 2026-12-22.** The user replaced the joint draft, build and play plan with "play first, alone": a floor of basic rules, and the net only at
decisions that matter. Stopped at iteration 88 of 750; whether full combat pays in training was not settled. The move list it uses (one creature at a time) stays useful for the new plan.

Stopped by the user's decision. If it goes on, it needs about 5 h on the PC to iteration 750; then `code/verdict.py` plays the deciding games. The automatic evals only show the trend.

## Sources
- `mtg/data.nosync/runs/play-steps/` (config, log.jsonl, ppo.out).
- Transcript `c33f5133-…jsonl` (lab session): user 18:06; launch command 20:18; start check 20:12 local. Related lab records `2026-12-21-mtg-lab-*`.
- Confidence: medium (the purpose is inferred from the commit and launch; no written plan found).
