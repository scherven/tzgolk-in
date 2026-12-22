---
id: 2026-12-11-brass-4p-search-playtime
title: Test-time Gumbel search over 4p-b i2603 in 4-player games
area: brass
kind: arena
status: done
started: 2026-12-11 00:31
ended: 2026-12-11 01:30
machine: mac
asked_by: user
recorded: reconstructed (selfplay/LEAGUE.md, transcript d34fba56)
related: [2026-12-09-brass-2p-search-debug, 2026-12-11-brass-search80-distill, 2026-12-12-brass-search-on-styles]
---

## Question
After the exploiters found nothing, is there still headroom over 4p-b's own moves? The user: "try some other stuff, you have about 8.5 hours." Search at play time is the one-step-improvement check from `TRAINING_LESSONS.md`.

## Setup
- Code: `selfplay/src/search.rs` as of `afe7876`+; inline arena loop in `code/session_commands.sh`.
- Agent: `search:inits/4p-b-i2603@sims=16,k=4,turns=10` (and variants) as one seat vs 3 × 4p-a i2720 and vs 3 × itself, 300 deals, seats rotated.

## Decision rule
None set.

## Results
| Agent (4p-b i2603) | vs 3 × 4p-a i2720 | vs 3 × itself |
|---|---|---|
| raw net | −0.59 ± 0.70 | 0 |
| sims 16, k 4, 10 turns | +3.64 ± 0.66 | +5.43 |
| sims 16, k 4, 4 turns | +3.03 ± 0.68 | +4.69 |
| sims 32, k 8, 10 turns | +3.70 ± 0.65 | +6.40 |

A search-to-game-end variant was started and stopped (unneeded; worst in 2p).

## Verdict
About +4.2 VP against an opponent the search can't predict: the policy is well short of its own one-step improvement, the clearest headroom found so far.

## Next
Triggered 4p search distillation ([2026-12-11-brass-search80-distill]) and later search on 4p-styles. Search stayed a play-time tool.

## Sources
`selfplay/LEAGUE.md` "Test-time search pays in 4p"; transcript d34fba56 05:31Z and 06:27Z Dec 11 (the background job's output file is gone; numbers from LEAGUE.md, which was written from it). Medium-high confidence.
