---
id: 2026-12-05-selfplay-setups-research
title: Literature research — which self-play setup for stochastic, hidden-hand euro games
area: selfplay
kind: analysis
status: done
started: 2026-12-05 17:00
ended: 2026-12-05 17:09
machine: mac
asked_by: user
recorded: reconstructed (committed report + research notes, session transcript ff16b729 2026-12-05)
related: []
---

## Question
Which self-play training setup (AlphaZero/MuZero-style search, PPO / policy gradient, CFR-family, expert iteration, leagues) fits a stochastic, hidden-information, multi-step-turn euro game like Wingspan, and which cheap measurements tell them apart for a new game?

Context: the Wingspan MCTS runs (c4a) had plateaued about 18 VP behind an outside PPO-trained net. An exploration check that afternoon had just shown our policy was close to uniform and root Q gaps were about 0.01. The user said "i'm also not against trying ppo" (2026-12-05). The decision that hung on it: keep tuning AlphaZero-style search, or build a PPO self-play baseline (and later a shared framework for every game).

## Setup
- Method: the `anthropic-skills:deep-research` skill. Four parallel research sub-agents (search-based methods, policy-gradient methods, imperfect-information and population methods, diagnostics), then one synthesis.
- Prompt (skill args, abridged): "How to choose a self-play RL training setup for a given board/card game, especially stochastic, hidden-information, multi-step-turn euro games (like Wingspan). Compare AlphaZero/MuZero-style MCTS+net …, PPO / actor-critic self-play …, CFR/ReBeL/Student of Games …, Expert Iteration, population/league training …"
- Outputs (committed in `85a3580`, 2026-12-06):
  - `reports/Self play setups for board games.md` (synthesis);
  - `research_notes/Self play setups for board games/{search_based_methods,policy_gradient_methods,imperfect_info_and_populations,diagnostics}.md`.
- Cost: about 10 minutes of agent time; no compute.

## Decision rule
None was set. This was literature research, not a measurement.

## Results
The report's headline conclusions:
- **Default:** cheap model-free self-play (PPO, REINFORCE with a baseline, or Deep Monte-Carlo) with a margin reward, on a fast simulator, is the strongest default for dice-and-draw euro games. Search should be added only where its Q differences measurably beat the noise floor, and then in the Gumbel form at 2–32 simulations.
  - Evidence: Big 2 PPO beat humans after about 3M games; DouZero beat MCTS-based DeltaDou; a 5,600-run benchmark found tuned PPO matched or beat CFR-style and population methods.
  - Caveat stated in the report: no study compares PPO and AlphaZero at equal compute on a stochastic euro game.
- **Four game properties decide the setup:** outcome noise per decision; whether hidden information is strategic or just future draws; simulations affordable per action; transitivity and player count.
- **CFR, ReBeL and R-NaD, and full leagues,** are only justified when bluffing or strategic cycles are central. A cross-play matrix should check for cycles before any league is built.
- **Seven cheap diagnostics for any new game:** noise floor; search slope; root signal-to-noise; target sharpness; value explained variance by turn; swap (handover) test; cross-play matrix.
- **Wingspan diagnosis:** a 200-simulation determinized search on a near-flat value landscape sharpens noise. The outside net's learner sees about 216k games/h against our 29k. Priority P2 was "build a PPO/REINFORCE baseline on your engine".

## Verdict
The conclusion was used.
- The same evening Wingspan `ppo1` was launched: pure self-play, policy-only collection, margin reward. By 07:40 the next morning it was the strongest approach: −7.2 ± 1.2 vs the outside net against −18.2 for the best MCTS agent (`reports/Overnight PPO results 2026-12-06.md`).
- PPO then became the core of the game-agnostic `selfplay/` framework (`afe7876`, 2026-12-09).
- The "measure target sharpness vs prior" diagnostic became a rule in `TRAINING_LESSONS.md` after Brass `search1`.

The research itself is not an experiment result. The PPO-over-search recommendation is supported in this repo by the Wingspan and Brass outcomes, not by a controlled equal-compute comparison.

## Next
- Wingspan PPO runs (Wingspan records), Brass PPO framework (`2026-12-09-selfplay-toy-game-agnostic`), and the noise/target checks in `TRAINING_LESSONS.md`.
- Don't redo this literature search for a new euro-style game without a new question. Run the seven diagnostics instead.

## Sources
- `reports/Self play setups for board games.md` and `research_notes/Self play setups for board games/*.md`, commit `85a3580` (certain).
- Session transcript `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl`, 2026-12-05 21:58–22:09 UTC: the user's messages, the skill call with its prompt, and the summary sent to the user (certain).
- `reports/Overnight PPO results 2026-12-06.md` for the follow-up (certain).
- The link from report to ppo1 launch is inferred from timing and the report's P2 item (high confidence).
