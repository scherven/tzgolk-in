---
id: 2026-09-09-tzolkin-trackshape-per-track-race
title: Per-track research shape race (R16 arms) - pre-registered, only the null arm partly run
area: tzolkin
kind: arena
status: abandoned
started: 2026-09-09 18:29 EDT
ended: 2026-09-09 23:32 EDT
machine: mac
asked_by: user
recorded: reconstructed (from rs/docs/FINDINGS-track-shape.md, rs/data.nosync/trackshape/, session c022ad4d and subagent a6424c69)
related: [2026-09-09-tzolkin-research-eval-vs-causal, 2026-09-09-tzolkin-research-free-grant, 2026-09-09-tzolkin-tilt-research-tilted-agent]
---

## Question
Does R16's scale-neutral change to the evaluator help the agent that ships? The change has two parts: redistribute the four per-track research sums in causal proportion, and delete the `lvl==2` +0.4 step. Does it shift which track the agent researches (towards Architecture, away from Extraction) at no cost in score?

The user (09-09 22:29Z): "start an agent on setting up a test for the research per-track weights and etc, but tell it not to edit eval.rs or start anything; just have it ready so we can run it after the current ones finish."

## Setup
- Code:
  - `rs/src/bin/trackrace.rs` and `rs/docs/FINDINGS-track-shape.md`, commit `901257d`, titled "built and not run". Pinned rev: `5a8f9d1`.
  - Arms are unapplied patches applied into a `git archive` copy, never the working tree. The arm is a property of the seat (a thread-local mask in `eval.rs`), so the prior and edge ordering see it too.
  - Uncommitted apparatus, copied into `code/` from `rs/data.nosync/trackshape/`: `run.sh`, `an.py` (contains the pre-registered `RULE`), `gen.py`, `tables.py`, `patches/*.patch` (`harness`, `both`, `redist`, `nostep2`, `mirror`, `step2x`), `PROVENANCE`.
- Command: `cd rs && TRACKRACE_CONC=8 data/trackshape/run.sh all`. The coordinator gave the user this command at 2026-09-10 03:12Z, and the user ran it.
- Agent that decides: `mcts:2048:heuristic:cp=0.06`, with 400 blocks per arm (`head` null 100, `step2x` 200). The winner was to be confirmed at `mcts:8192:heuristic:deeper` with 200 blocks. Seeds 4,000,000+.
- Budget: core (head + both + mirror) 4.3 CPU-h; all six arms 9.1; with confirmation 15.9.
- Blend arm specified and deferred: `NetBatch::mix` has no per-seat arm mask, so it would cost about 250 CPU-h.

## Decision rule
Pre-registered (§6.1, `RULE` in `an.py`). There is one look, at the registered block count. `both` lands if all four hold:
1. the centred-score lower bound is ≥ -0.10;
2. `shift` = (ΔArchitecture levels - ΔExtraction levels) lies entirely above +0.05;
3. |total levels| ≤ 0.15;
4. the paired `both - mirror` difference lies entirely above 0.

It claims points if the score interval is above 0 and the mean is ≥ +0.40.

It refutes R16 if any of these holds:
- `shift` is inert at half-width ≤ 0.02;
- the score is distinguishably negative;
- `both` ≈ `mirror` (the paired interval contains 0 at half-width ≤ 0.40).

It is inconclusive if the armed seat reaches level ≥ 2 in fewer than 5% of games.

## Results
Only the `head` null arm ran: **85 of 100 blocks** (340 games), on 2026-09-09 23:21-23:32 EDT. The log reached 80/100 at about 4-6 s per block of wall time, then stopped. `an.py` output, saved in `results/an_output.txt`:
- centred **-0.226 [-1.157, +0.704]**;
- win rate 0.278 [0.233, 0.323];
- `shift` -0.090 [-0.203, +0.022];
- total levels -0.066;
- P(level ≥ 2) = 0.256, well above the 5% gate.

SD per block is **4.33**, against the 3.9 assumed. At that SD, a half-width of 0.40 needs about 450 blocks per arm, not 400.

Pre-run checks (`logs/`, copied to `results/`):
- `--verify` on the head and harness binaries: 6 seeds, 0 disagreements, identical scores. The harness is bit-identical with the mask off.
- `--probe`: the largest evaluator perturbation any arm makes is 0.51 points on a maxed track, and 0.08 on level-1 steps.

No treatment arm (`both`, `mirror`, `redist`, `nostep2`, `step2x`) was ever played.

## Verdict
Unanswered. The null behaves: it is within noise of 0, and the uptake gate passes. But R16 has never been tested on the shipping agent.

Why the run stopped is not recorded. That night the coordinator also suggested a 20k self-play run, with "Don't run all three at once". Next morning it reported the head arm had "got 85 blocks … before stopping". From 09-10 the project moved to the network ladder, and this was never resumed.

## Next
- To resume: `rs/data.nosync/trackshape/run.sh status`, then `run.sh all`. Note the pinned rev `5a8f9d1` (`run.sh check` warns when HEAD has moved; the patches may need `gen.py` regeneration).
- Paths inside `run.sh`/`PROVENANCE` say `rs/data/trackshape`. `rs/data` is now a symlink to `data.nosync`.
- Plan about 450 blocks per arm, given the measured SD.
- The shipping agent is now network-based. §5 says the heuristic-only arms do not reach a net blend, so this may matter less than it did.
- Don't re-run `head`. 85 blocks are on disk and `run.sh` resumes.

## Sources
- `rs/docs/FINDINGS-track-shape.md` (§0.1, §6.1-6.3, §7.2-7.3, §9). Commit `901257d`.
- On disk: `rs/data.nosync/trackshape/` (`PINNED_REV`, `bin/PROVENANCE`, `logs/`, `out/head-mcts_2048_heuristic_cp=0.06.jsonl`, 85 lines; the lock file holds PID 69369, which is dead).
- Transcript `c022ad4d-2e63-463b-bc70-9327f34a42b4.jsonl`:
  - user request at 22:29Z;
  - apparatus rescued from the scratchpad into `rs/data/trackshape` at 2026-09-10 03:09Z;
  - command handed to the user at 03:12Z;
  - "85 blocks of its head null arm" reported at 12:49Z.
- Subagent `agent-a6424c6953fa732d5.jsonl` (22:29-23:14Z).
- Confidence: high on what exists. It is inferred that the user started the run, because the agents were all stopped at 03:12Z and the files date from 03:21Z.
