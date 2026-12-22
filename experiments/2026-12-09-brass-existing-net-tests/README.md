---
id: 2026-12-09-brass-existing-net-tests
title: Tests with existing nets, habits replay, cross-play, pilot round robin, opening swap, biased copies
area: brass
kind: analysis
status: done
started: 2026-12-09 15:40
ended: 2026-12-09 16:16
machine: mac
asked_by: user
recorded: reconstructed (selfplay/LEAGUE.md, transcript d34fba56)
related: [2026-12-09-brass-local-max-probes, 2026-12-09-brass-4p-a-b, 2026-12-09-brass-pilot-critic-ab]
---

## Question
Without new training, what can existing nets say about the scout opening and diversity? The user agreed these are "rather shallow answers, since they still rely on 4pb's inherent biases. Still, I think they're worth running."

## Setup
- Code: `ed61307` (`brass/ai/src/bin/habits.rs`), `5f23170` (arena `--a-until PHASE --a-then SPEC` handover, `net:PATH#GROUP=MULT` biased agents). Inline drivers verbatim in `code/session_commands.sh`.
- Habits: replay 300 kept games per checkpoint, every 10th iteration, for pilot-b, 4p-a, 4p-b (`brass/data.nosync/habits/`).
- Cross-play: 4p-a i783 vs 4p-b i763, argmax, 200 deals rotated. Round robin: pilot-b i300…i2600, 500 deals. Opening swap and biased copies: 4p-a/4p-b i780, 1,000 deals rotated.

## Decision rule
None set.

## Results
- Habits: pilot-b's round-1 scout went 0% → 100% between i500 and i1400 while cotton fell 1.8 → 0.04 per player-game; 4p-b inherited it; 4p-a never scouts in round 1; Pottery III 0.00–0.01 per player-game everywhere.
- Cross-play: 1 × 4p-a vs 3 × 4p-b −10.0 ± 0.8 (7% wins); 1 × 4p-b vs 3 × 4p-a +1.7 ± 0.9 (28%).
- pilot-b round robin is fully transitive; e.g. i1400 beats i800 by +12.4, i2600 beats i2000 by +3.5 (all outside CI).
- Opening swap (lone seat): 4p-b throughout +1.98 ± 0.43 in a 4p-a field, 0 in a 4p-b field; 4p-a opening then 4p-b −2.23 ± 0.44 / −5.66 ± 0.40; 4p-b opening then 4p-a −12.16 ± 0.47 / −18.58 ± 0.38 (4p-a throughout −11.14 in a 4p-b field).
- Biased copies: only "no scout" is a real style (alone −4.45 ± 0.37; one plain 4p-b among three of them +5.62 ± 0.38); all others ±0.0–0.6 VP. Pottery ×8 moved Pottery I 0.72 → 0.82, Pottery III stayed 0.
- `results/session_outputs.txt` has the full tables.

## Verdict
pilot-b's switch to scouting was real progress; each net's mid-game needs its own opening, so the swap can't show that a fast opening is worse in itself; logit-biased opponents (D4) are too weak to give diversity with argmax nets and were demoted. Field asymmetry (4p-b gains less against a 4p-a field) was left for exploiter and league tests.

## Next
[2026-12-10-brass-exploiters], [2026-12-11-brass-league-vs-cont] (biased copies used only as league entries).

## Sources
`selfplay/LEAGUE.md` "Evidence from existing runs" and "Tests with existing nets"; transcript d34fba56 20:40–21:17Z Dec 9. High confidence.
