---
id: 2026-12-22-infra-gpu-engine-merit
title: Would a Magic engine built for the graphics card be faster
area: infra
kind: probe
status: done
started: 2026-12-22
ended: 2026-12-22
machine: both
asked_by: user
recorded: live
related: [2026-12-22-mtg-model-small-tests, 2026-12-21-infra-engine-speedups, 2026-12-21-infra-compute-options]
---

## Question
User, 2026-12-22: "see if there is any merit to designing it for the GPU, and if that would even speed it up." Last night's literature review (`mtg/research/bridge2/05-literature.md`, part 5) advised against a rewrite in one line, without numbers of our own.

## Setup
- Reading: Madrona (SIGGRAPH 2023, table 1 and 2) and CuLE (arXiv 1907.08467), from the PDFs; pkmn/engine's TESTING.md; the review above.
- Our engine: line counts of `mtg/phase.nosync/crates/engine/src`, test files and test modules counted apart; memory of one game from the largest
  resident size of `mtg-play collect --mode 1` with 1, 10 and 64 games at once on one thread (Mac).
- Where training time goes: the first two pilots of `model-tests` on the PC, 8 updates each.

## Decision rule
None set before; a reading and sizing job.

## Results
**Same game, same rules code, card against processor (Madrona, RTX 4090 against a 32-thread i9-13900K), steps a second:**

| | Hide and Seek | Overcooked | Hanabi (a simple card game) |
|---|---|---|---|
| Processor, compact engine | 160,000 | 1.2M | 4.1M |
| Card, the same program moved over | 45,000 | 1.1M | 4.1M |
| Card, redesigned for it | 1.9M | 40M | 21M |
| Earlier public simulator, processor | 6,900 | 9,700 | 13,000 |

- Moving a program over as it is gained nothing (0.3 to 1 times). They measured under 2% of the card in use, because games doing different things can't share its lanes.
- Redesigned, the card game gained 5 times over the processor. It used 6% of the card's arithmetic: memory traffic was the limit.
- The compact engine alone, on the processor, was about 320 times the public Hanabi simulator. pkmn/engine reports about 1,650 times Pokemon Showdown,
  also on a processor. Most of the gain comes from the compact rewrite, not from the card.
- CuLE (Atari): games drifting apart cost at most 30%, but there every game runs the same small emulator.

**Our engine:** about 750,000 lines without tests (1.08M more in tests), 176 fields per card on the table, 46 of them lists, maps or shared data. A game in play takes
roughly 0.5 MB (32 MB more for 63 more games; rough). That is the pointer-heavy, branching kind that the card handles worst.

**Training time on the PC, seconds per 1,000 games:** 113 with the floor (arm A), 24 without (arm B), of which about 3 are learning. The floor's look-ahead is about 80% of
training time.

## Verdict
No. The present engine moved to the card would probably be no faster. Only a new, compact engine would gain, and most of that gain would come on the processor too.
It would have to be written again card by card and checked against phase game by game. FDN alone has 286 cards; the roadmap has many sets.
Inference, not measured: no part of phase was run on a graphics card.

## Next
- First: make the floor look ahead less often or more cheaply. It is 80% of the time and needs no new engine.
- A compact FDN engine on the processor is worth pricing only if the long run is still improving with more games when it ends.

## Sources
- https://madrona-engine.github.io/shacklett_siggraph23.pdf, https://arxiv.org/abs/1907.08467, https://github.com/pkmn/engine/blob/main/docs/TESTING.md
- goonew's CUDA port of a Pokemon card engine (2.08M choices/s, RTX 3090, about 30,000 lines) is quoted from the review; the page could not be read again.
