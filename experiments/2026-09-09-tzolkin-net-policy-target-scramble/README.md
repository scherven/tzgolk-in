---
id: 2026-09-09-tzolkin-net-policy-target-scramble
title: Policy targets were scrambled (edge index != head slot), 75% of policy rows unlearnable, Take head untrained — found, fixed, pinned
area: tzolkin
kind: audit
status: done
started: 2026-09-09 16:50
ended: 2026-09-09 17:20
machine: mac
asked_by: user
recorded: reconstructed (rs/docs/FINDINGS-net.md N28-N31, N43; race files smoke-pri*; transcript c022ad4d subagent a0720a46; see Sources)
related: [2026-09-09-tzolkin-net-champ-scratch-value, 2026-09-09-tzolkin-net-policy-prior-races]
---

## Question
Brief item (b): "What the policy head is worth, now that it has targets." Before racing a net prior, the agent built an offline policy probe and checked whether the training targets map onto the heads the way the engine reads them.

## Setup
- Probe: `valprobe` `VALPROBE_POLICY=1` — rebuilds each held-out `TREE_EDGE` visit distribution and scores the net prior, the one-ply `eval::heuristic` softmax (`Priors::OnePly`), and uniform (CE, top-1). Committed `2105d81`.
- Arena screen `smoke-pri`: `mcts:512:<pre-fix net>:deeper,pri=eval` vs `mcts:512:heuristic:deeper`, solo, `bin3/arena`, 20 blocks; `smoke2-pri` (same with fixed p2000) launched with 4 in flight and produced 0 blocks. Commands in `code/smoke_pri_and_fix_runs.sh`.
- Fixes (committed `2105d81`): `src/ffi.rs` new `tzolkin_edge_slots` and `tzolkin_edge_choices`; `train/features.py` builds targets/masks from `encode::edges`, drops out-of-range visits, applies the policy loss only on the mover's perspective row; `train/model.py` pointer query gains `cell_emb`/`step_emb`, `ptr_rows`, `pi_deep` (w 1.0) / `pi_fast` (0.25); `train/arch.py` `D_CHOICE = 96`; `train/selftest.py` `test_slot_map_is_not_the_identity`.

## Decision rule
Agent's rule after N30: every prior arm is screened offline with the policy probe before it gets arena time.

## Results
Slot-map mismatch, `features.py` vs `encode::edges` (N28): Beg 37.7%, Mode 0.0%, Placing 32.3%, **PickWorker 100.0%**, ExtraDay 0.0%.

Pre-fix net (1,000 steps), 8,348 positions: the net beat one-ply only on Mode and ExtraDay (the two correct heads); lost on Beg/Placing/PickWorker; **Take CE 2.074 vs uniform 2.011 and one-ply 0.817** (pointer head never trained). ALL: CE 1.219 vs one-ply 0.995; top-1 0.437 vs 0.574.

Second bug: 4x perspective augmentation applied to policy targets — from 3 of 4 seats the input does not identify the mover, so **75% of the policy gradient was noise** (N29).

Arena (N30, `results/smoke-pri.*`): pre-fix prior **−21.52 (−23.89, −19.16)**, 20 blocks, win 0.000 (0 of 80 games); 942 s wall; 214.5 µs/eval inside the net at mean batch 4.6. A flat prior measures −21.9 at 2,048 (N43a), so the scrambled prior was worth nothing.

After the fix (N31): `Take` pointer covers 92.4% of Take nodes at the 64-candidate cap; 1,009 of 1,024 sampled records carry a policy target (836 before); 60-step trial `pi_deep` 1.834→1.593; selftest 16/16 pass; manifest unchanged (SMALL 70 tensors).

## Verdict
The policy path had been training five heads on permuted targets, three quarters of them on unidentifiable rows, and one head (Take, 18% of nodes, widest) not at all. Invisible from the loss curve; caught by an offline probe that costs ~20 s against a race's 440+ s, and the probe predicted the arena's sign and size. Fixed and pinned by a test that fails if the map ever becomes the identity again.

## Next
p2000 trained with the fix → 2026-09-09-tzolkin-net-policy-prior-races. Every number from nets before this fix (warm-s2053, ft-champ, smoke, fx1000) carried scrambled or absent policy heads; their *value* results are unaffected because `Priors::OnePly` discards the net's priors.

## Sources
- `rs/docs/FINDINGS-net.md` N28-N31, N34, N37, N43 (commit `2105d81`).
- `c022ad4d-…/subagents/agent-a0720a46bfcccd2f2.jsonl`.
- `rs/data.nosync/races/smoke-pri.{jsonl,txt}`, `smoke2-pri.{jsonl,txt}` (copied; smoke2 is empty).
- Confidence: high. N30 quotes the 11-block reading (−20.77); the file holds the 20-block final (−21.52).
