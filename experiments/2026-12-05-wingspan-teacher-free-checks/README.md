---
id: 2026-12-05-wingspan-teacher-free-checks
title: Teacher-free plateau checks: target audit, plateau rule, handover to the same net at 10× sims, per-move regret
area: wingspan
kind: analysis
status: done
started: 2026-12-05 13:05
ended: 2026-12-05 16:44
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-05-wingspan-handover-r1-ablation, 2026-12-05-wingspan-target-ab-offline, 2026-12-03-wingspan-c2-ladder-runs]
---

<!-- wingspan-backfill -->

## Question

The user: "okay. now let's diagnose what we did wrong. with c* and with v*, we spent time narrowing hyperparameters, but we seem to have missed what actually mattered…" (2026-12-05 13:05 local), "how can we generalize these ideas to arbitrary environments" (13:10), and asked for engine/tooling changes that would catch such problems in any game (13:44, "make sure it's on a new branch, we're still running stuff", 14:15). Would checks that need no outside net have found Wingspan's problem?

## Setup

Branch `framework-diagnostics`, worktree `~/wingspan-diag` (commits `ee9310b`, `bdb1c12`; not merged to main):
- `tools/audit_target.py`: spread, sensitivity to +5 points, flat share and win-bit share of candidate value targets on replay or results (also on Tzolk'in replay, `--tzr`).
- `tools/plateau.py`: teacher-free plateau rules on a run's ledger (gate points < 1 for 3 gens, or anchor gain inside its CI over 5 gens).
- `src/bin/diag.rs` + `tools/diag_report.py`: handover to a stronger agent (`--strong mcts:2000`, the same net at 10× sims), per-move regret, value logging; c3b gen 9, 100 blocks per arm, seed 23 (`data.nosync/experiments/diag-handover-c3b9/`).

## Decision rule

none set; compared each check's verdict with what the outside net (xarena) had shown.

## Results

- **`diag-handover-c3b9-selfstrong`** (logged 2026-12-05 16:44:43): hypothesis: Teacher-free handover (strong = same net at 10x sims) localises c3b gen9's weakness to round 1, as the their-net handover did. Flag/setup: `diag --strong mcts:2000 --handover strong:R\|ours:1, 100 blocks each, seed 23`. Baseline: c3b gen9@200 vs itself: -0.54+-1.09. Metric: paired focal margin change. Result: **2.58** ± 1.61. Threshold: none. Decision: **measured: same shape, quarter of the size**. Note: strong r1 +2.6, r1-2 +3.5, r1-3 +4.2, all game +5.0; strong r2-4 (ours r1) +2.8. Round 1 = about half of what search can add, like their net (9-11 of 18.7). But 10x search finds only ~5 of the 18.7-pt gap: the rest is strategy search does not reach. Per-move regret (3496 moves) is flat by round (0.005/move) and did NOT localise; handover did. Score head predicts own final score 19 pts low in round 1, 5 low in round 4, even in self-play (check the head's scale before trusting).

From `TRAINING_LESSONS.md` ("What the teacher-free checks found on Wingspan (tested 2026-12-05)"):
- Target audit: the old blend is 99% win bit on every data set tried, Tzolk'in's included.
- Offline target A/B: +4.0 ± 1.1 for margin (`2026-12-05-wingspan-target-ab-offline`).
- Plateau rule fires at c2d gen 8–12 and c3a/c3b gen 7–9, where xarena also showed the plateau; c2d actually ran to gen 29.
- Handover to the same net at 10× sims: same shape as handover to their net (round 1 ≈ half of what search adds) but only ~5 of the 18.7 points.
- Per-move regret was flat across rounds and did not localise the problem; handover by phase did.

## Verdict

The teacher-free checks would have found the problem: the target audit on day 0, the plateau rule ~17 generations earlier on c2d, and handover-to-self localised to round 1. Per-move regret did not work. Search alone does not find the missing strategy (10× sims recovers ~5 of 18.7 points).

## Next

Written up as `TRAINING_LESSONS.md` ("Before the first long run", "Investigating a plateau without a reference player") and `wingspan/RETROSPECTIVE.md` §4. The branch's tools were not merged to main.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `diag-handover-c3b9-selfstrong` (certain); `TRAINING_LESSONS.md` (committed `85a3580`; the plateau and audit numbers are only there, not in a run folder).
- Session transcript `4a21dd1f-fb19-4f5e-a6bc-a5128ae003cd.jsonl` (2026-12-05 13:05–16:45 local); `git log framework-diagnostics`.

