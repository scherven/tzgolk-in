---
id: 2026-12-22-infra-compact-fdn-engine
title: Is a compact rules engine for FDN worth writing
area: infra
kind: analysis
status: done
started: 2026-12-22
ended: 2026-12-22
machine: mac
asked_by: user
recorded: live
related: [2026-12-22-infra-gpu-engine-merit, 2026-12-22-mtg-floor-responses-speed, 2026-12-21-infra-engine-speedups]
---

## Question
User, 2026-12-22: "Also look more into a compact rewrite". A small engine for FDN, two players, written for the processor, in place of phase during self-play.

## Setup
A helper agent read the code and counted from phase's own card data (286 FDN cards and their tokens); two one-thread profiles on the Mac with net i00080. Scripts in `code/`:
`count_blocks.py` (what the cards need), `handover.py` (how often a partial engine would do), `run.sh`, `parse_sample.py`, `prof_split.py` (time shares).

## Decision rule
None set before. It was asked to say no if the evidence says no.

## Results
**What the cards need (measured):** 148 pieces that each need code of their own: 56 effects, 22 keywords, 16 triggers, 16 statics, 14 continuous changes, 13 costs, 6 replacements,
5 others; 341 with filters, targets, conditions and quantities. The base rules (stack, layers, combat, paying) come on top. 14 cards have no rules of their own beyond keywords.

| Most common pieces built | 20 | 40 | 80 | 120 | 148 |
|---|---|---|---|---|---|
| FDN cards playable | 62 | 122 | 215 | 262 | 286 |

With 80 pieces about 4% of human decks could be played, and about 0.1% of pairings: a partial engine can't play whole games.

**Speed it could bring (estimated; Mac time shares on the PC's pilot times), seconds per 1,000 games:**

| Engine | With the floor | Without |
|---|---|---|
| Today, quick level 1 | 113 | 24 |
| 10 times as fast | 16 | 6 |
| 50 times as fast | 7 | 4.6 |

After that, learning (3 s) and our own code and net (1 to 2 s) are the limit.

**A small simulator for the look-ahead only:** combat is already arithmetic (1% of judging). Casting and resolving spells is the cost, which is where cards differ. With 80 pieces it could take
41 to 64% of positions at best, for at most twice the speed.

**Other sets (measured):** DSK needs 68 pieces FDN lacks (146 of 286 cards need nothing new), KHM 48 (145 of 280).

**Keeping it exact:** shuffles, order of moves and triggers, and land payment would have to match phase; two of the four parts of `engine_check.py` would need a new way to compare.
Others' copies matched 98 to 99% of steps and were still withdrawn, or needed 11 rounds of fixes.

## Verdict
Not now. The gain would be large (perhaps 5 to 15 times in training), but it is a second rulebook, all of it needed before the first usable game, and about half of each new set's cards would
need more code. The look-ahead had cheaper savings: see 2026-12-22-mtg-floor-responses-speed.

## Next
Look again only if the long run is still improving with more games when it ends. Then first look at managym (manabot's Rust engine; its page lists 517 FDN Limited cards). Nothing of it was
downloaded or tested; speed and licence are unknown.

## Sources

