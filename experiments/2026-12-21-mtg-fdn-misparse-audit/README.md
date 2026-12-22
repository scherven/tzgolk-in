---
id: 2026-12-21-mtg-fdn-misparse-audit
title: FDN misparse audit — all 281 draftable cards read clause by clause against phase's parsed program
area: mtg
kind: audit
status: done
started: 2026-12-21 20:11
ended: 2026-12-21 20:20
machine: mac
asked_by: user
recorded: reconstructed (mtg/FDN_AUDIT.md, fdn-audit findings, commits, session 4a81ad7f; see Sources)
related: [2026-12-21-mtg-ori-check, 2026-12-16-mtg-engine-fix-queue]
---

## Question
Phase marks all FDN cards supported, but the ORI check showed "supported" can hide parses that play differently from the card. Are any FDN
cards wrong — i.e. was FDN training distorted? User: "Also check fdn again for bad parses just in case; be thorough" (2026-12-21 20:11
local), then "Is cat collector implemented correctly" (after the first pass).

## Setup
- Code: `mtg/tools/parse_dump.py fdn` (commit `c2e4d6a`) wrote each card's Oracle text next to its program (`card-data.json`, base
  `996879e`) in five chunks (`mtg/data.nosync/fdn-audit/chunk-{1..5}.txt`, ~50–60 KB each, not copied).
- Five reviewer subagents, one per chunk: targets/filters, amounts, durations, conditions, optionality, trigger events, costs, modes. Odd
  shapes checked against phase's types, engine code or tests before being called bugs. Briefs and commands in
  `code/transcript-commands.txt`.
- No games played (the play check is in the ORI record).

## Decision rule
none set; a card counts as a bug only with a proof from phase's code or tests.

## Results
281/281 checked (`results/findings-{1..5}.md`):

| Card | Rarity | Problem | Confidence |
|---|---|---|---|
| Secluded Courtyard | U | coloured mana can't pay creature-type activated abilities (`OnlyForCreatureType`, `allows_activation` false; `phase-ast/src/types/mana.rs:976`) | medium–high |
| Cat Collector | U | "first time during each of your turns" counts its own firings (`OncePerTurn`), so an earlier gain that turn doesn't stop a Cat | high (edge case; missed in first pass, found on re-check) |
| Vanguard Seraph | C | same "first time each turn" pattern | low (edge case, surveil 1) |

About 30 suspicious shapes cleared (Curator of Destinies piles, Soul-Shackled Zombie/Lathril splits, Burst Lightning kicker, Liliana −9).

## Verdict
FDN's rules data is clean apart from one bug and one pattern ("first time each turn" lowered to a once-per-turn trigger limit). Training
on FDN so far was not meaningfully distorted by misparses. The first pass missed Cat Collector, so single-pass audits can miss edge cases.

## Next
- Fix the pattern in the parser/engine (all such cards), and Secluded Courtyard, after the phase upstream merge; queued with the ORI fixes.
- Same method (parse_dump + chunked reviewers) is the template for DSK before training on it.

## Sources
- Certain: `mtg/FDN_AUDIT.md` (commits `dcfaf07` 20:18 and `3aa0bb8` 20:19), `mtg/data.nosync/fdn-audit/findings-*.md`, `parse_dump.py`.
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`, 01:10–01:40 UTC 2026-12-22 (local = UTC−5).
- Confidence: high.
