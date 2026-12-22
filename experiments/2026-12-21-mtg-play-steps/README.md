---
id: 2026-12-21-mtg-play-steps
title: Play PPO with stepwise combat (one attacker/blocker at a time), from averaged weights
area: mtg
kind: run
status: running
started: 2026-12-21 20:18
ended:
machine: mac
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

## Decision rule
Set 2026-12-21 21:20, before the first eval (iteration 25). The candidate is the average of the last 200+ saved nets
(`mtg/tools/avg_nets.py`), always judged over 2,000+ deals; the automatic 400-deal evals (+-2.5 points) only show the trend.
- Averaged net vs c08 at or above 0.55 by iteration 750: full combat is worth training for; replay the 6,400 judge decks with it,
  refit the deck scorer and make it the start net of the next run.
- 0.52 to 0.55: compare with `avg-1060-1960` (0.525 vs c08), which costs nothing. Only a gain over that net counts as combat's.
- Below 0.52 after cooling: full combat does not pay at this budget; keep stepwise mode for correctness, not for strength.
- Also play it against phase:hard (rooms) and the heuristic bot before calling it stronger.

## Results
17 iterations by 20:47 (~100 s each on a loaded Mac): critic EV ~0.37–0.44 held out, entropy ~0.36–0.40, KL ~0.02, parity ≤ 2.3e-4. No eval yet (first at iteration 25, vs c08, 400 deals).

## Verdict
Too early to say.

## Next
Read the iteration-25 and later evals vs c08. Set a stopping rule (e.g. vs c08 within its CI of 0.5 for three evals) if none exists.

## Sources
- `mtg/data.nosync/runs/play-steps/` (config, log.jsonl, ppo.out).
- Transcript `c33f5133-…jsonl` (lab session): user 18:06; launch command 20:18; start check 20:12 local. Related lab records `2026-12-21-mtg-lab-*`.
- Confidence: medium (the purpose is inferred from the commit and launch; no written plan found).
