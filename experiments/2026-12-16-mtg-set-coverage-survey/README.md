---
id: 2026-12-16-mtg-set-coverage-survey
title: Phase card coverage for every draftable set and four cubes, and the unsupported cards in the first five sets
area: mtg
kind: audit
status: done
started: 2026-12-16 10:39
ended: 2026-12-16 10:44
machine: mac
asked_by: user
recorded: reconstructed (committed docs + session 45bf9d78/4a81ad7f transcripts; see Sources)
related: [2026-12-16-mtg-engine-fix-queue, 2026-12-21-mtg-ori-check]
---

## Question
Which sets and cubes can phase-rs play with nearly all cards working, and which cards are missing in the first sets we planned to use
(M10, KTK, ISD, ROE, RTR)? User: "show me every set and its coverage" (2026-12-16 10:42 local), at the start of the MTG project. This chose
the first training sets and the list of cards for the engine fix agents.

## Setup
- Inputs: phase's published `coverage-data.json`, `coverage-summary.json`, `draft-pools.json` from data.phase-rs.dev (phase commit
  `cd94384`, 2026-12-16), downloaded to the session scratchpad; CubeCobra lists for four cubes (thepaupercube, modovintage, LSVCube,
  wtwlf123).
- Code: inline `setcov.py` and other one-off commands, copied verbatim from the transcript into `code/transcript-commands.txt`. None was
  committed.
- Counting: distinct cards on normal pack sheets (no basics, no foil/bonus-only sheets such as FDN's special guests). "Missing" = at least
  one clause phase cannot parse (it becomes a no-op in play).

## Decision rule
none set.

## Results
- 179 draftable sets. Best: M19 96.9% (8 of 260 missing), EMA/IMA 96.8%, FDN 96.7% (9 of 271; 3 C/U). Most core-style sets 94–97%; Un-sets
  15–50%. DSK 88.9% (30 missing, 16 C/U), KHM 84.4%, ORI 90.5% (24, 15 C/U).
- Cubes: Pauper Cube 97.6% (11/450), MTGO Vintage 94.6%, LSV 93.8%, wtwlf123 92.6%.
- First five sets: 91 of 1,204 cards unsupported — M10 11/229 (no C/U), KTK 22/249 (7 C, 5 U), ISD 23/249, ROE 13/228, RTR 22/249. Card-by-card
  reasons in the doc.
- Full tables: `mtg/SET_COVERAGE.md`, `mtg/UNSUPPORTED_FIRST_SETS.md` (commit `50a7262`).

## Verdict
No set is fully supported; parse coverage alone does not prove a card plays correctly. The first-five-set list went to the engine fixers.
Later caveat (2026-12-21): the table is phase's *public* data from before our fix branches, so it is out of date for sets we fixed (FDN is
0 missing in our copy; DSK 8).

## Next
- [2026-12-16-mtg-engine-fix-queue](../2026-12-16-mtg-engine-fix-queue/README.md) (fix agents for these cards, then FDN/DSK/KHM).
- [2026-12-21-mtg-ori-check](../2026-12-21-mtg-ori-check/README.md) re-did the count for ORI from our own phase build and found misparses
  that phase marks "supported" — do not read SET_COVERAGE.md as "plays correctly".

## Sources
- Certain: `mtg/SET_COVERAGE.md`, `mtg/UNSUPPORTED_FIRST_SETS.md`, commit `50a7262` (2026-12-16 10:44).
- Transcript `45bf9d78-b533-4350-a75b-f599a598a9fb.jsonl` (commands 15:39–15:46 UTC, local = UTC−5) and `4a81ad7f…jsonl` (user request
  15:42 UTC; the 2026-12-22 00:02 UTC note that the table is stale for fixed sets).
- Confidence: high; the cube fetch commands are in the transcript extract only if they matched the filter (cube lists themselves not kept
  except `mtg/data.nosync/cubes/thepaupercube.txt`).
