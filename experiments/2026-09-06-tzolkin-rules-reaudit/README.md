---
id: 2026-09-06-tzolkin-rules-reaudit
title: Rules audit 2 - re-audit of the fixes, gear sizes, and the starting-tile false positive
area: tzolkin
kind: audit
status: done
started: 2026-09-06 22:20 EDT
ended: 2026-09-06 23:13 EDT
machine: mac
asked_by: user
recorded: reconstructed (from rs/RULES-AUDIT.md "Second audit" and session c4bd7590, 2026-09-07 02:20-03:13Z)
related: [2026-09-06-tzolkin-rules-audit-cge-rulebook]
---

## Question
Were audit 1's fixes right, and did they miss anything? The user asked to "rerun the audit agent, it did good work" (02:08Z). In the middle of the re-audit, the user added two physical checks from their own copy of the game:
- "counting on my copy: chichen has 10 spaces, the others have 7" (02:24Z);
- the full composition of all 21 starting tiles (03:08Z).

## Setup
- Code: the same pre-commit tree, landed in `944a06a`. Tests are in `rs/tests/rules.rs`.
- Method: a second agent re-read the rulebook against the post-fix code. The tile list was compared with the code's table by a program, as a multiset.
- Verification: rules 49, tree 19 and encode 18 tests pass, plus 400 fuzz games clean at 27.0 rounds (03:13Z).

## Decision rule
none set. Fix every confirmed finding. A finding that contradicts the physical components loses to the components.

## Results
Twelve findings, all fixed (`rs/RULES-AUDIT.md` "Second audit" table):
- Gear sizes. After the user's count, the gears were changed to 7/10, and the re-audit then reverted them to 8 and 11. The printed numbers run 1..7 and 1..10, plus an unnumbered entry space 0. Rulebook p.10 is decisive: a worker on space 6 blocks the extra day and one on space 7 does not. The revert also restored Chichen's free-choice space 10.
- Tikal 5: audit 1's fix had let both steps go on one temple, and a test asserting that violation had been written. Rewritten so the two steps must be on two different temples.
- Temple-top flip: it fired on a step that went nowhere, so the extra-day privilege could be refreshed forever.
- Extra day (B4): it blocked on the last space instead of the second-to-last. Also: it was gated twice, it could run past the end of the calendar, and (C2) it resolved the food day on the wrong round.
- Passing (A17) was still silently legal in three drivers.
- Pity (C1) could not be reached from `sample_legal_move`, and its test was vacuous.
- `Effect::Corn` was an i8 that wrapped on large exchanges; widened to i16.
- Irrigation was offered while a corn tile was showing.
- The gear turned once more after final scoring.
- **B7 was a false positive.** The rulebook's p.16 glossary covers starting tiles and building effects together. The user's 21 tiles matched the code's table exactly, as a multiset. The table was renumbered to match the components and pinned by a test, and the speculative `TileEffect` machinery was reverted.
- Still open: B8 (the extra-day decision is not enumerable by `legal_moves`).

## Verdict
Three of the twelve findings were regressions introduced by audit 1's fixes, and two audit claims (the gear-size reading and B7) were confidently wrong. The physical components settled both. Lesson recorded at the time: an audit's confident findings need checking against the components. Four times so far, a "fix" had broken correct Go behaviour.

## Next
- Rules frozen by the user ("we will not be changing the rules", 02:40Z), apart from bugs found later against the rulebook: [2026-09-09-tzolkin-rules-research-tracks](../2026-09-09-tzolkin-rules-research-tracks/README.md).
- Don't re-litigate gear sizes (8/11) or the starting tiles (checked against a physical copy). Both are pinned by tests.

## Sources
- `rs/RULES-AUDIT.md` header and "Second audit" section (commit `944a06a`).
- Transcript `c4bd7590-6b82-4185-8b9a-4915817d4c60.jsonl`: assistant messages at 02:28Z (change to 7/10), 02:54Z (re-audit result and revert), 03:13Z (tile multiset match, B7 false positive). User messages at 02:24Z and 03:08Z.
- Confidence: high.
