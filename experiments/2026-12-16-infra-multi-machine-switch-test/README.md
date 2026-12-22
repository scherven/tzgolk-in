---
id: 2026-12-16-infra-multi-machine-switch-test
title: Training on two computers — portable kernel parity, run switching and shared collection, tested on one Mac
area: infra
kind: test
status: done
started: 2026-12-16 15:54
ended: 2026-12-16 16:36
machine: mac
asked_by: user
recorded: reconstructed (commit messages 8b2c012 and 8479fca; session transcript 4a81ad7f 2026-12-16)
related: [2026-12-16-mtg-dryrun-pair-draft, 2026-12-16-infra-machine-bench, 2026-12-17-infra-mac-pc-reachability]
---

## Question
Can a training run move between the Mac and a second LAN computer (probably Windows), and can both computers play games for one run, without losing or duplicating iterations?
- The user, 2026-12-16: "i don't want to have to physically move them over, ideally it would be something where i say like 'switch' and the training switches, or i can press a button on a dashboard". Then: "Is it possible to have multiple computers training simultaneously? like can they both contribute".
- Prerequisite: the net's matrix maths used Apple's Accelerate, so nothing could run on Windows.

## Setup
- **Portable kernel:** a built-in sgemm used off macOS (feature `portable` on the Mac for parity tests). Compared with Accelerate on the Mac: logp difference and speed. Commit `8b2c012`.
- **Switch:** `selfplay/tools/trainctl.py` (server per computer, dashboard, `switch`, mirrors, `sync-code` via git bundles). Test: two trainctl servers on this Mac on their own ports and configs. A run was moved from one to the other and back, including an immediate stop (`--now`). Commit `8b2c012`.
- **Shared collection:** `selfplay/train/shared_collect.py`. The owner splits each iteration's games by measured speed, helpers collect with their own build and return a tar, and the owner merges.
  - Test: two local servers with 4 threads each, then a helper killed mid-run.
  - Commit `8479fca`.
- Uncommitted test code: none recovered. Server ports and scratch run names are not in the record.

## Decision rule
None written down. Implied bar: an identical training log across a switch (no gap or duplicate iteration), and parity under about 1e-5 for merged iterations.

## Results
- **Portable kernel:** logp matches Accelerate within 2e-6, at the same speed. This unblocked Linux, WSL and Windows builds.
- **Switch:** the training log stayed continuous across both moves and the stop-now, with no gaps or duplicates.
- **Shared collection:**
  - merged iterations kept every game, with logp parity under 2e-6;
  - the split converged to the measured speeds, about 50/50 for two equal local servers.
  - **Bug found:** a dead helper cost that iteration its share (801 of 1,500 games). Fixed so the owner plays missing games itself and skips a down helper for 5 minutes. Retest: iteration 9 played its 701 missing games locally and kept all 1,500.
  - Also fixed: the run's own past-net paths were wrongly flagged as outside the run, so the shared path was skipped.
- **Not tested here:** a real second computer, or Windows.

## Verdict
Passed on one Mac. Real cross-machine use then exposed Windows-only failures:
- `fdn-play-night1` died at iteration 136 because Windows can't delete a net that trainctl is serving (`b6d7d01`);
- `fdn-draft-ab-shape` stopped at iteration 10 when `state.pt` couldn't be replaced while the Mac's mirror copied it (`27670b5`);
- `os.replace` races on `status.json` (`scorer_gen`).

The first real shared iteration (`2026-12-16-mtg-dryrun-pair-draft`, 22:01) fell back correctly when the PC helper answered on stale code. On 2026-12-17 helping was still "never tested end to end"; a missing-data-file gap was found and fixed in `0f56c74`.

## Next
- `trainctl.py switch RUN OTHER` is the standard way to move runs (memory `multi-machine.md`); `switch` for stopped jobs came in `4f76d5a` (12-21).
- Test servers use their own ports (8771/8772) and their own `TRAINCTL_CONFIG`. Never `pkill` by pattern: on 2026-12-16 that killed the user's real server (memory `kill-by-pid.md`).

## Sources
- Commit messages `8b2c012` (2026-12-16 16:07) and `8479fca` (16:36): test descriptions and parity numbers (certain).
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`: the user's messages 2026-12-16 20:54 and 21:23 UTC; results at 21:07 and 21:28–21:36 UTC (certain).
- Windows follow-ups: commits `b6d7d01`, `27670b5`, `0f56c74`.
- Times are local (UTC−5).
