---
id: 2026-12-22-infra-antikythera-test
title: Antikythera against phase - speed and rulings
area: infra
kind: test
status: done
started: 2026-12-22
ended: 2026-12-22
machine: mac, pc
asked_by: user
recorded: live
related: [2026-12-22-infra-fast-engine-survey, 2026-12-22-infra-compact-fdn-engine]
---

## Question
User, 2026-12-22: "Yeah let's do it. Test it on the PC as well." Is Antikythera really 50 to 100 times as fast as phase on our FDN decks, and does it judge the same positions the same way?

## Setup
Antikythera 55367f25 (2026-12-20), copied to `mtg/data.nosync/engines/antikythera`; its one build script only packs its card files. Our timing program is `code/bench`.
- Speed, whole games: random against random on human FDN decks, processor time per game, per turn and per decision. phase: `mtg-play arena --a random --b random`. Same computer, one thread and several.
- Speed, look-ahead: copy a game, deal the hidden cards anew, play one option to its end; the same for phase from the floor's profile.
- Rulings: our 97 puzzles and the findings in `mtg/FDN_AUDIT.md`.
- Rulings, as done: instead of only the puzzles, every one of our 286 FDN cards in one fixed position (`code/position.json`) in both engines, playing out every choice both of them offer:
  (1) cast or activated from hand and battlefield, (2) on the battlefield, attacking alone, no block or each single block, then on to the opponent's next upkeep. The sets of end positions are compared.
  `code/phase_outcomes.rs` (copy into `mtg/ai/examples/`, `cargo build --release -p mtg-ai --example phase_outcomes`), `code/bench/src/bin/aky-outcomes.rs`, `code/compare.py`.
  Also the engine's own rules tests (`aky-scenarios`). The puzzles themselves were not replayed.
- Mac and PC. The PC is running model-tests-3, so its timings are taken with one or two threads beside that.

## Decision rule
Set before any result: less than 10 times phase on whole games with human decks, on the same computer: drop it. 10 times or more and at most 5% of rulings wrong: worth porting the player layer to,
once the long run shows that more games help. More wrong rulings: list them and ask.

## Results
**Speed, whole games (Mac, processor time, random players, same 200 human decks):**

| | phase | Antikythera |
|---|---|---|
| Milliseconds a game, 1 thread | 74 | 0.74 (0.74 to 1.09 with the Mac busy) |
| Turns, decisions a game | 28, 636 | 26, 630 |
| Games per processor second, 8 threads, busy | 10.7 | 915 |

**About 100 times phase, 85 times with 8 threads on a busy Mac.** Greedy games take 0.48 ms. In 19,000 games: no crash, no endless game, 3 draws; the longest game took 0.7 s.
Look-ahead: copy 1.7 µs, deal the hidden cards anew 1.5 µs, one option played to its end 8.5 µs. Not timed the same way in phase.

**Rulings:**

| | Cases with something to play | Same end positions |
|---|---|---|
| Cast or activated | 324 | 310 |
| Attack and end of turn | 213 | 207 |

- **Antikythera wrong, 5 cards of 285 (1.8%).** "Destroy target artifact, enchantment, or creature with flying" is read as if flying were asked of all three: Broken Wings, Vivien Reid, Make Your Move (power 4). Exorcise (DSK)
  has the same wording; not tested. Grim Tutor and Rune-Scarred Demon may find nothing, which "search for a card" doesn't allow: a bad choice offered, no more.
- **Missing:** Temporal Manipulation.
- **phase wrong, 1 card.** Chandra, Flameshaper's -4 never asks for the division: every target takes 8 damage. New; not in `mtg/FDN_AUDIT.md`.
- **phase offers fewer choices, no wrong result:** how trample damage is split (4 cards), Drakuseth hitting both players, some surveil and pile splits, big divisions. Probably on purpose, to keep computer players' lists short.
- **Not rulings:** four mana sources that phase taps itself; Abyssal Harvester (probably our setup makes phase think the graveyard was filled this turn); six cards that can't be placed alone (Auras, creatures of size 0);
  Genesis Wave, where both programs stop before all choices are seen.
- **phase's known faults:** the card texts of Secluded Courtyard, Cat Collector and Vanguard Seraph are written correctly in Antikythera's files; read, not played.
- **Its own tests:** 32,413 scenarios, none fail, 375 skipped, 1.7 s. 105 of our 286 cards are never named in them, the misread ones among them.

**Not covered:** two or more cards acting together, long games, blocks by several creatures, the opponent's turn, DSK and KHM.

**PC (idle, one thread, processor time, the first 200 human decks of `fdn-decks.jsonl`), run by the PC's session after the user's yes:**

| | phase | Antikythera |
|---|---|---|
| Milliseconds a random game | 304 (100 games, start-up included) | 0.91 (two runs of 3,000) |
| Greedy game | | 0.56 |
| Copy, new deal, one option played out | | 2.2, 1.7, 12.4 µs |

**About 330 times.** phase is 4 times as slow on the PC as on the Mac, Antikythera 1.2 times; why phase loses so much there was not looked into. phase's game length on these decks was not measured.
No crash or endless game in 9,000. Build with 2 jobs: 2 min 55 s.


## Verdict
Passes the preset rule on both computers: 100 times on the Mac, about 330 on the PC (10 asked), 1.8% of cards wrong (5% allowed). Worth porting the player layer to, but only once the long run shows that more games help, as agreed.
Measured on single cards, so the real share of wrong rulings in whole games is likely higher.


## Next
- User, about 14:45, to the PC's session: "Stop everything queued and download it, i think we're going to switch off phase anyway". The switch itself is not decided yet.
- If the long run still improves with more games: port the floor and the encoders (about 6,000 lines are tied to phase), then play the same decks in both and compare win rates.
- Before that, the same comparison for DSK and KHM, and a fix of the misread wording.
- phase: Chandra, Flameshaper to the pattern fixer.


## Sources
Antikythera 55367f25; phase 67b16c33; tzgolk-in 40cd76d (program `play-q6`, built from 55cc209).
