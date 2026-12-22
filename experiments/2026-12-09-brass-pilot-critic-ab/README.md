---
id: 2026-12-09-brass-pilot-critic-ab
title: Brass 2p PPO pilot, plain critic (pilot-a) vs residual critic (pilot-b)
area: brass
kind: pilot
status: done
started: 2026-12-09 00:19
ended: 2026-12-09 08:19
machine: mac
asked_by: user
recorded: reconstructed (run folders, brass/ai/README.md, session transcript d34fba56; see Sources)
related: [2026-12-09-brass-2p-search-debug, 2026-12-09-brass-search1-distill-2p, 2026-12-09-brass-4p-a-b]
---

## Question
Stage 1 of the Brass training plan (`brass/docs/TRAINING-PLAN.md`): does policy-only PPO on the new Brass layer train cleanly at 2 players, and which critic is better: a plain critic, or a critic that learns a residual on top of "VP if the era ended now" (planner B's proposal)? The user approved it on 2026-12-09: "yes start stage 1, then write the search harness code, assuming it goes well."

## Setup
- Code: commit `afe7876` (`selfplay/` framework, `selfplay/train/ppo.py`), `fd05ddc` (`brass/ai/`, `brass/ai/pilot.py`, `brass/ai/campaigns/pilot.json`). Ran from `brass/ai/pilot.py` under launchd service `brass-pilot`.
- Command: two runs side by side, `--players 2 --games 1000 --eval-every 25 --eval-deals 200 --threads 6`; `pilot-b` adds `--residual`. Configs in `brass/data.nosync/runs/pilot-{a,b}/config.json` (lr 3e-4, 3 epochs, clip 0.2, ent 0.01, 256×6 net, past-prob 0.2).
- Scale: 8 h each, pilot-a 2,556 iterations, pilot-b 2,600 iterations (about 2.5 M games each), ~6 s/iteration, ~610 games/s collection.
- Evaluation: every 25 iterations vs greedy bot and an earlier panel net, 200 paired deals. Final head-to-head: `brass-sp arena --a net:pilot-b/i02600 --b net:pilot-a/i02550 --deals 1000` (code/session_commands.sh).

## Decision rule
From the plan's early-abort rule: if by iteration 300 Pass/Loan/Scout is still over 20% of actions, or the net does not beat the greedy bot, audit the pipeline before touching hyperparameters. A vs B: keep the better critic by paired head-to-head (no threshold written).

## Results
- Both beat greedy by about +103 VP and ~99% wins from iteration ~450 on (saturated).
- Pass/Loan/Scout share 15–18%, under the 20% abort line. Rust/PyTorch parity ~1e-5 all night.
- Both still improving at the end: vs own i1000, +11 VP (A) and +10 VP (B).
- **pilot-b vs pilot-a, 1,000 paired deals: +8.46 ± 0.86 VP, wins 68.9 ± 2.1%.**
- Self-play mean score: pilot-b 175.7 at the end (peak 176.9); pilot-a peak 160.8.
- Turn-action entropy 2.4 → 0.5. Action mix: network 30%, brewery/coal 11–13% each, loans 11–12%, iron 9%, cotton/manufacturer/pottery 1–6%.
- Same command also ran search at 32 sims, k 8 over pilot-b: −9.78 ± 3.23 VP vs the raw net (100 deals). That led to [2026-12-09-brass-2p-search-debug].
- Files: `results/eval_summary.txt` (every eval json), `results/habits-pilot-b.jsonl` (habit curves, from `brass/ai/src/bin/habits.rs` run later), `results/session_outputs.txt`.

## Verdict
The pipeline passed the abort checks. The residual critic (pilot-b) is clearly better (+8.5 VP); it became the default (`--residual`) for every later Brass run. Caveat: one seed per arm.

## Next
- pilot-b's final state seeded `search1` and `4p-b` ([2026-12-09-brass-search1-distill-2p], [2026-12-09-brass-4p-a-b]).
- Later habit replay showed pilot-b switched to a round-1 scout opening and dropped cotton between iterations 500 and 1,400; a round robin showed that switch was real progress ([2026-12-09-brass-existing-net-tests]).
- Don't re-run the plain-vs-residual A/B without a new reason.

## Sources
- `brass/data.nosync/runs/pilot-a`, `pilot-b` (config.json, status.json, log.jsonl, eval/); `brass/data.nosync/runs/pilot.log`.
- `brass/ai/README.md` (pilot description, measured speeds, noise floor ±1.6 VP at 400 deals).
- Transcript d34fba56 (2026-12-09 05:21Z launch message; 13:59Z results message and the arena command). Numbers are from logs and the arena output: high confidence.
