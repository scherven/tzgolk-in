---
id: 2026-12-21-mtg-ori-check
title: Magic Origins (ORI) as a stepping stone before DSK — card check against phase's parses, plus a 50-room play check with FDN as baseline
area: mtg
kind: audit
status: done
started: 2026-12-21 19:56
ended: 2026-12-21 20:05
machine: mac
asked_by: user
recorded: reconstructed (mtg/ORI_CHECK.md, ori-check/rooms, lab queue step 001, rescued scratch scripts, session 4a81ad7f; see Sources)
related: [2026-12-21-mtg-fdn-misparse-audit, 2026-12-16-mtg-engine-fix-queue, 2026-12-16-mtg-set-coverage-survey, 2026-12-21-mtg-lab-extensibility]
---

## Question
Is ORI playable in our phase build before we try a harder set? User: "Ok I actually think that going straight to dsk is going to be a bad
idea. Let's verify on ORI. Any unimplemented or wrongly implemented cards?" (2026-12-21 19:56 local), then "For the cards in Ori you said
are not covered, prove why with a line of code each" (20:07), "Ok yeah fix those (or queue up the fix after the Mac calms down)" (20:11).

## Setup
- Card check: phase's own coverage verdicts (`phase.nosync/data/coverage-data.json`, our base `996879e`, Dec 16) over ORI's 252 draftable
  cards (`code/ori_cov.py`, `code/set_cov.py`); parse spot-check of all 32 "supported" renown/spell-mastery/transform cards
  (`code/ori_tricky.py`); per-card parse fragments from `card-data.json` for the proofs (`code/ori_ast.py`). All rescued scratch.
- Play check: lab queue CPU step `001-ori-set-check` (`code/queue-step-001-ori-set-check.json`) =
  `mtg/tools/set_check.py --rooms 50 --threads 6 set:ORI set:FDN` (snapshot in `code/set_check.py`; untracked in git) — heuristic agents,
  600 games per set; reports unfinished/stuck games, crashes, refused moves, timing, unknown/face-down cards. Cards flagged unsupported are
  banned from the ORI pool.
- Phase upstream sync attempt: `tools/sync-phase.sh` (log `mtg/data.nosync/ori-check/sync-phase.log`).
- Other commands: `code/transcript-commands.txt`.

## Decision rule
none set explicitly; implied: ORI is usable if the flagged cards can be fixed or banned and the play check shows no stuck games or
refusal spike relative to FDN (the lab's ext set-check thresholds later used refusals > 5x FDN or time > 2x FDN as failure).

## Results
- Card check: 26 cards (27 faces) flagged missing/misparsed → 89.7% coverage (vs 96.7% FDN in public data; 100% FDN in our copy); 14 are
  C/U. Proofs (`results/ori-proofs.md`): 24 really broken (25 faces), 2 likely false alarms (Joraga Invocation, Sentinel of the Eternal
  Watch). Worst: Swift Reckoning destroys nothing without spell mastery; Chandra's Fury hits your own creatures; Chandra, Fire of Kaladesh
  exiles what it pings and never flips; Prism Ring and Gilt-Leaf Winnower much stronger than printed.
- 32 supported renown/spell-mastery/transform cards read: no errors found.
- Play check (`results/set-ORI.json`, `results/set-FDN.json`, `results/set-check-summary.log`):

| set | cards | banned | games | unfinished | refusals /100 games | games with a refusal | ms/game | turns | unknown named |
|---|---|---|---|---|---|---|---|---|---|
| ORI | 257 | 23 | 600 | 0 | 0 ± 0 | 0% | 420 ± 19 | 19.5 ± 0.5 | 0.22% |
| FDN | 286 | 0 | 600 | 0 | 60.7 ± 41 | 3.0% | 530 ± 23 | 18.7 ± 0.4 | 0% |

  FDN refusals are concentrated: Priority | Divine Resilience 292, Priority | Midnight Snack 72, then a few CastNotCompletable.
  ORI "unknown named" are the flip walkers' faces (Liliana, Kytheon, Nissa, Jace).
- Phase upstream: 132 unmerged commits; sync stopped on 18 conflicts and aborted (phase unchanged); none of them appears to fix an ORI card.

## Verdict
With the 23 flagged cards banned, ORI runs cleanly (no stuck games, no refusals, faster than FDN). The card check shows phase's "supported"
is not enough and several common-slot cards are wrong, so ORI needs the 24 fixes before training on the full set. Caveat: the play check
banned the broken cards, so it did not exercise them; it also does not prove correct rules for unbanned cards.

## Next
- Queued: phase merge of upstream (agent resolving 18 conflicts, 2026-12-21 20:13), then the 24 ORI fixes, regenerate card data, rebuild,
  rerun ORI and FDN play checks.
- Surprise worth a look: FDN shows 0.61 refusals per game in this check (Divine Resilience, Midnight Snack), although the session said
  "FDN's play check… did pass earlier".
- Led to [2026-12-21-mtg-fdn-misparse-audit](../2026-12-21-mtg-fdn-misparse-audit/README.md).

## Sources
- Certain: `mtg/ORI_CHECK.md` (commit `e6c8e8d`, 20:00), `mtg/data.nosync/ori-check/rooms/set-{ORI,FDN}.json|.log`,
  `mtg/data.nosync/lab/queue/cpu/001-ori-set-check.{json,log,done}`, `ori-check/sync-phase.log`.
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`: user 00:56, 01:07, 01:11 UTC 2026-12-22; reports 00:59, 01:01, 01:08, 01:13 UTC
  (local = UTC−5). Scripts from `experiments/recovered/scratch/619014157578/`.
- Note: ORI_CHECK.md still says the play check is "to do" and lists 26 cards; the play check has since finished and the proofs reduced it to 24.
