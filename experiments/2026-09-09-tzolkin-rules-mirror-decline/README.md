---
id: 2026-09-09-tzolkin-rules-mirror-decline
title: May a player decline an affordable mirror (building #30, Uxmal 5)?
area: tzolkin
kind: audit
status: stopped
started: 2026-09-09 13:16 EDT
ended: 2026-09-09 14:06 EDT
machine: mac
asked_by: agent
recorded: reconstructed (from tests/rules.rs, commit 2846dda, and session d19d47d8)
related: [2026-09-09-tzolkin-rules-research-tracks, 2026-09-06-tzolkin-rules-audit-cge-rulebook]
---

## Question
`FINDINGS-research.md` B4 left this open: `spaces::uxmal::mirror_choices` drops skips and adds `Corn(-1)` to every choice. That would force a player at Uxmal 5, or one building #30, to pay for and take the mirror action. The rulebook frames the mirror as a privilege, and RULES-AUDIT A9 says "do nothing" must be offered. The coordinator suggested this as a background task, and the user started it in a separate session (`task_947b114b`).

## Setup
- Code: `rs/src/spaces/uxmal.rs`, `rs/src/options.rs` (`Payoff::Mirror`), and the test `a_mirror_the_player_can_afford_may_still_be_declined` in `rs/tests/rules.rs`. These landed in checkpoint commit `2846dda` (2026-09-09 13:58 EDT, 195 tests).
- Method: check whether declining was already reachable some other way (`choices_for_worker`'s own skip, `dominated_dedup`). Then add the decline where it was missing, prove the test fails without the fix, and measure the change in generation width as `FINDINGS-generation.md` does.

## Decision rule
From the brief: only change code if declining is not reachable some other way. Measure the width cost, because the change widens every option list that reaches a mirror.

## Results
- Reachability: **Uxmal 5 already had a decline**, because `choices_for_worker` prepends the skip, as it does for every space. **Building #30 did not.** The fix went into the one consumer that has no outer skip.
- The test fails before the fix (the last option listed was A9's forced worker, `-1 corn, unlock, +2pt`) and passes after. All 78 rules tests pass.
- On the game-facing path, `dominated_dedup` removes the decline again when the mirror target is Palenque 1 ("-1 corn, +3 corn" dominates doing nothing). That is sound, so this is a contract fix rather than a play-strength fix. The test asserts at the option-generation layer for that reason.
- Width measurement: **not finished.** The interleaved run showed both digests moving and the edge count *dropping* after adding a choice. The session hit its limit at 18:06Z, while it was investigating why.

## Verdict
The rules fix is real and committed: building #30 can now be built without taking the mirror. The cost in generation width was never measured, and one unexplained observation stands: edge count dropped after adding a choice.

## Next
If generation width or node counts are being re-measured anyway, check that the edge-count drop is explained by `dominated_dedup`. No other follow-up was recorded.

## Sources
- Transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/d19d47d8-6d74-4b89-9bff-62f6cb3725de.jsonl` (2026-09-09 17:16-18:06Z): brief and progress messages.
- `rs/tests/rules.rs::a_mirror_the_player_can_afford_may_still_be_declined` (first appears in `2846dda`).
- Confidence: high for the fix. The width observation comes from an assistant message just before the session died and was never confirmed.
