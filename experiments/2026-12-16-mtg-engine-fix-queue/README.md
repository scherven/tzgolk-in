---
id: 2026-12-16-mtg-engine-fix-queue
title: Phase engine fix branches — KTK, RTR/M10, ISD/ROE, FDN/DSK, KHM, deferred cards, refusal patterns (one agent at a time)
area: mtg
kind: audit
status: stopped
started: 2026-12-16 10:46
ended: 2026-12-16 21:05
machine: mac
asked_by: user
recorded: reconstructed (phase.nosync branch logs, memory note pattern-fixer, session 4a81ad7f; see Sources)
related: [2026-12-16-mtg-set-coverage-survey, 2026-12-21-mtg-ori-check, 2026-12-21-mtg-fdn-misparse-audit]
---

## Question
Can the cards phase cannot parse in our target sets be fixed in phase itself, with general (no one-card-hack) parser/engine changes that
break nothing else? User: "Fix them in phase" / "Have subagents fix them" (2026-12-16 10:45–10:46 local); "Actually can we also finish
implementing FDN, DSK, and KHM" (13:24); "We didn't do any one card hacks right… feel free to make engine changes or whatever as long as
can verify we didn't break anything else" (13:36); "finish fdn and dsk, then khm, then everything else in that queue" (16:23); "let's just
do the fdk/dsk finisher, and the refusal one; let's shelve khm and the non-(fdn/dsk) deferred cards" (16:43).

## Setup
- Repo: our phase checkout `mtg/phase.nosync`, one worktree + branch per agent (`mtg/phase-wt.nosync/*`), base `tzgolk/base`.
- Agents (subagents with briefs in the session scratchpad, not recovered): KTK (+Syncopate, Rakdos's Return; 24 cards), ISD+ROE (34),
  RTR+M10 (+Liliana of the Veil, Sarkhan the Mad; 31–33), then FDN+DSK (42), KHM (43), deferred cards, refusal patterns.
- Checks per branch: full parser/engine suites before and after, clippy, coverage of every phase card (no newly unsupported card),
  runtime witness tests; reviewer grep for card names in engine/parser source (one-card-hack check).
- After four concurrent engine builds swapped the 24 GB Mac (17.5 GB swap, 35-min builds, MPS OOM), rule: one engine agent at a time,
  fast-build rules (cargo check loop, targeted test targets, warm target/, full suite once).

## Decision rule
Merge a branch only if: no new test failures, no clippy warnings, no card supported at baseline becomes unsupported, and no card names in
engine/parser logic.

## Results
| Branch | Outcome | State in phase.nosync |
|---|---|---|
| `tzgolk/fix-ktk` | done; 9 cards deferred (need new machinery) | 2 commits, **not merged into base** (merged into `fix-deferred`) |
| `tzgolk/fix-rtr-m10` | done; 23 deferred (incl. ~13 big rares not attempted) | 5 commits, not in base (in `fix-deferred`) |
| `tzgolk/fix-isd-roe` | 17 of 34 supported (12 fixes + 5 already correct), 17 deferred; 41,803 engine tests pass, 1 stack-size test fails at base too | 5 commits, not in base (in `fix-deferred`) |
| `tzgolk/fix-fdn-dsk` | DONE `c552c66cce`, merged into `tzgolk/base` `996879e820` (with upstream and `tzgolk/perf`); FDN 0 banned, DSK 4 deferred (Coordinated Clobbering, Paranormal Analyst, The Tale of Tamiyo; The Jolly Balloon Man a lexicon false positive) | in base |
| `tzgolk/fix-khm` | paused by the user; WIP `f4a48f3b27` | shelved |
| `tzgolk/fix-deferred` | KTK+RTR/M10+ISD/ROE merged, ~55 hardest cards; paused before committing work | shelved |
| `tzgolk/fix-patterns` | refusal/bug-pattern agent paused; WIP `7299148846` | queued, not restarted |

- One-card-hack review: KTK, RTR/M10, ISD/ROE and FDN/DSK had card names only in tests.
- Deferred reasons (KTK/RTR/M10): damage-prevention shield split prompt, last-known information of a countered Adventure, per-counter
  triggers, nonland card-name choice, chosen-colour counts, face-down look, exile-from-stack cost, plus wrong-but-deep cases.

## Verdict
FDN/DSK reached the bar and are the only fixes in the phase base used by every later run. The first-five-set fixes exist on branches but
never reached `tzgolk/base`, so M10/KTK/ISD/ROE/RTR still play with phase's Dec-16 gaps. Parse coverage reached 100% for FDN in our copy,
but the 2026-12-21 audits show "supported" still hides misparses.

## Next
- Phase upstream had 132 unmerged commits by 2026-12-21; `tools/sync-phase.sh` stopped on 18 conflicts (merge agent started 2026-12-21).
- ORI fixes and the FDN audit's Secluded Courtyard / "first time each turn" pattern queued as engine work
  ([2026-12-21-mtg-ori-check](../2026-12-21-mtg-ori-check/README.md), [2026-12-21-mtg-fdn-misparse-audit](../2026-12-21-mtg-fdn-misparse-audit/README.md)).
- Never run several phase engine builds at once on the Mac.

## Sources
- Certain: `git -C mtg/phase.nosync log tzgolk/base..tzgolk/<branch>` for each branch (read 2026-12-21); memory note `pattern-fixer.md`.
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`: assistant reports 2026-12-16 15:49, 17:05, 18:27, 18:37, 19:53, 21:25, 21:41 UTC
  (local = UTC−5) for counts and outcomes; user messages quoted above.
- Uncertain: exact fixed counts for KTK and RTR/M10 (only deferred counts were reported); agent briefs were in a scratchpad that is gone.
