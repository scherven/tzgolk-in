---
id: 2026-12-09-brass-search1-distill-2p
title: search1, 2p search-guided training (distil the Gumbel improved policy)
area: brass
kind: run
status: stopped
started: 2026-12-09 09:40
ended: 2026-12-09 11:12
machine: mac
asked_by: user
recorded: reconstructed (run folder, TRAINING_LESSONS.md, transcript d34fba56)
related: [2026-12-09-brass-2p-search-debug, 2026-12-11-brass-search80-distill, 2026-12-11-brass-saux]
---

## Question
Search adds about +6 VP at play time. Does training the 2p net toward the search's improved policy (expert-iteration style) make the net itself stronger? The user picked "Search-guided training" when offered it or more PPO.

## Setup
- Code: `afe7876` (`selfplay/train/ppo.py --search`), campaign `brass/ai/campaigns/search1.json` (`fd05ddc`).
- Settings: 2p, 400 games/iteration, every decision searched (`sims=16,k=4,turns=10,all=1`), policy target = improved policy, value target = final margin at full weight (`--pvcoef 1.0`), window 5, 1 epoch, lr 1e-4, no past opponents, init `pilot-b/state.pt` (i2600). Eval every 3 iterations vs pilot-b i2600, 300 deals.
- Scale: 1.5 h budget, 25 iterations (~206 s each, ~1.5 searched games/s).
- Evals at iterations 3, 6, 9 crashed (opponent path in the file name) and were re-run afterwards (code/session_commands.sh).

## Decision rule
None written. Informal: it should pull ahead of the net it started from.

## Results
| Iteration | 3 | 9 | 15 | 24 |
|---|---|---|---|---|
| margin vs pilot-b i2600 (VP) | −1.04 ± 0.86 | −0.60 ± 1.3 | −5.4 | −8.8 ± 1.3 |

- Policy entropy 0.54 → 1.38; KL(target‖policy) 0.66 → 0.94; self-play score 174 → 150.
- Search over the trained i24 net vs raw pilot-b: −3.95 ± 2.19 (150 deals); the same search over the start net: +14.89 ± 1.55.
- `results/eval_summary.txt`, `results/session_outputs.txt`.

## Verdict
Failed. The improved-policy targets were flatter than the prior: with 16 sims each candidate's q averages ~4 noisy rollouts (±5 VP ≈ ±5 logits), so the net learned a flat mix of its top moves. Not a code bug.

## Next
- Lessons written to `TRAINING_LESSONS.md` ("Search-guided training: check the target is sharper than the prior").
- 4p training went back to plain PPO ([2026-12-09-brass-4p-a-b]). Search distillation was retried in 4p with argmax targets ([2026-12-11-brass-search80-distill]), as an auxiliary loss ([2026-12-11-brass-saux]) and as expert iteration ([2026-12-12-brass-4p-expert]); all failed.
- Don't train on full improved-policy distributions from 16-sim searches again.

## Sources
`brass/data.nosync/runs/search1/` (config, log.jsonl, eval/), `brass-search1.log`; `TRAINING_LESSONS.md` (table); transcript d34fba56 16:19–16:23Z. High confidence.
