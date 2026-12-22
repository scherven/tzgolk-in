---
id: 2026-12-16-mtg-fdn-pick-pretrain
title: FDN pick net pretrained on 17Lands human picks (behaviour cloning)
area: mtg
kind: run
status: done
started: 2026-12-16 14:10
ended: 2026-12-16 14:46
machine: mac
asked_by: user
recorded: reconstructed (run folder, mtg/TRAINING.md, session transcript; see Sources)
related: [2026-12-16-mtg-fdn-draft-1, 2026-12-17-mtg-draft-reward-ab, 2026-12-18-mtg-bridge-run]
---

## Question
Can a draft net trained by behaviour cloning on 17Lands FDN Premier Draft picks predict held-out human picks well enough to be the starting drafter (and the init for draft RL)? The user asked to "start with the importer, split, and pretraining" (2026-12-16 14:00) after deciding to begin with FDN.

## Setup
- Code: `mtg/train/pretrain.py` (first committed a4fdff0 at 14:52, after this run started; the run used the working copy that became that commit), `mtg/train/pick_baseline.py`, importer `mtg-17l picks`.
- Command (from `mtg/TRAINING.md`):
  `python3.12 train/pretrain.py --data data.nosync/human/fdn-premier --run data.nosync/pretrain/fdn-pick --device cpu`
  after `mtg-17l picks --set FDN --holdout-from 2024-12-06 --holdout-every 20`.
- Inputs: 17Lands `draft_data_public.FDN.PremierDraft.csv.gz` (not copied here). Held out: drafts started on/after 2024-12-06 plus a 1-in-20 hash slice.
- Scale: 2 epochs (17 shards per epoch), CPU, about 36 minutes. Config in `results/config.json`, per-epoch held-out metrics in `results/eval.jsonl`.
- Baseline: pick-rate ranking (`pick_baseline.py`).

## Decision rule
none set.

## Results
Held-out share of picks matching the human (960,897 held-out picks):

| Model | All | Top drafters | Picks 2–5 | Picks 6–9 | Picks 10–15 |
|---|---|---|---|---|---|
| Pick-rate ranking | 44.3% | 46.0% | 39.7% | 36.9% | – |
| Pretrained net (epoch 1 log) | 68.3% | 69.6% | 64.4% | 64.9% | 75.9% |

Held-out NLL 0.823. Output: `mtg/data.nosync/pretrain/fdn-pick/{net.safetensors,state.pt}`.

## Verdict
The pretrained pick net is a strong imitation drafter (68% top-1 vs 44% for pick-rate ranking) and became the init for every draft RL run and the rollout policy for draft search. Later the bridge final eval found it is no better than the heuristic drafter in real pods (0.670 vs 0.666), so imitation alone did not give draft strength.

## Next
Init for `fdn-draft-1`, the draft A/Bs and `bridge-draft`; rollout policy of draft search (`2026-12-17-mtg-search-draft-17l`). Human-pick top-1 on this split became the "drift from humans" measure for RL drafters.

## Sources
- `mtg/data.nosync/pretrain/fdn-pick/` (config.json, eval.jsonl), `mtg/data.nosync/pretrain/fdn-pick.log` (tail).
- `mtg/TRAINING.md` "Pick pretraining" (table of results).
- Transcript `4a81ad7f-…jsonl`, user message 2026-12-16 14:00 local.
- Confidence: high for numbers (log + doc); the exact command line is from the doc, not the shell history.
