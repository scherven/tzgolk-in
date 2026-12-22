---
id: 2026-12-20-mtg-card2vec-b1
title: card2vec b1 — per-ability encoder a2, fine-tuned vs frozen, on FDN self-play values (clean) and 17Lands GIH (curiosity), with colour controls
area: mtg
kind: probe
status: done
started: 2026-12-20 09:18
ended: 2026-12-20 12:27
machine: mac
asked_by: user
recorded: reconstructed (run folder runs/c2v-b1, card2vec/b1 outputs, commit 59b5c60, session 4a81ad7f; see Sources)
related: [2026-12-19-mtg-card2vec-a1, 2026-12-20-mtg-heur-blue-diagnosis]
---

## Question
Is card strength in the encoder at all, given a better read-out (MLP or full fine-tuning) and a per-ability encoder? Tested on the only clean
target (FDN heuristic self-play games-in-hand win rate) and on 17Lands as a curiosity. User: "whats next for card2vec" (2026-12-20 02:00
local), then "Can we try the encoder on the human data as well just to see. We downloaded that all right. Okay and then let's make those
small fixes and run the fdn check" (09:13). Decides whether card2vec is carried into the nets / many-set targets.

## Setup
- Code: commit `59b5c60` — `mtg/tools/card2vec2.py` (a2: each ability is its own short sequence, set-pooled into the card; no truncation of
  long cards) and `mtg/tools/c2v_finetune.py` (arms; FDN task = 5-fold CV over cards x 2 repeats; l17 task = 5 folds of whole sets over 37
  sets; `--decolour` strips colour from the target; scores by card class, ability kind, and new cards).
- Job: trainctl `c2v-b1` = `lab_job.py mtg/data.nosync/card2vec/b1-steps.json` (copied to `code/b1-steps.json`). Steps: `pretrain-a2`
  (15 epochs, 47 min), `fdn` (18 min), `fdn-decolour` (17 min), `l17` (67 min), `l17-decolour` (41 min).
- Arms: `colours`, `small`, `big` (bag of tree tokens), `frozen:a1|a2` (ridge), `mlp:a1|a2`, `ft:a1|a2` (fine-tune pretrained), `ft0:a1|a2`
  (same architecture, random init, fine-tuned). All baselines get colour (smoke test showed colour alone gives rho 0.71 on FDN self-play;
  without it the encoders looked falsely ahead, 0.80 vs 0.58).
- FDN target: `sp-heur` games-in-hand WR from 8,000 all-heuristic FDN rooms (clean, no human data). 17Lands: GIH WR (yardstick only).

## Decision rule
none set explicitly; implied: fine-tuned encoder must clearly beat `big` (interval above 0) to justify carrying it forward.

## Results
17Lands, mean rho over 37 held-out sets (`b1/l17.log`, `b1/l17-decolour.log`):

| Arm | all cards | colour removed |
|---|---|---|
| colours | 0.183 | — |
| small | 0.363 | 0.327 |
| big | 0.435 | 0.412 |
| frozen a1 / a2 | 0.361 / 0.362 | 0.313 / 0.305 |
| mlp a1 / a2 | 0.364 / 0.380 | 0.332 / 0.327 |
| ft a1 | 0.402 | — |
| **ft a2** | **0.450** | 0.410 |
| ft0 a1 / ft0 a2 | 0.363 / 0.362 | — / 0.300 |

- ft:a2 − big = +0.015 [−0.002, +0.033], wins 23/37 sets (tie). ft:a2 − ft0:a2 ≈ +0.09 and ft:a2 > frozen:a2 in 37/37; a2 − a1 (ft)
  = +0.048, 32/37 sets. New-card scores equal all-card scores for every arm.

FDN self-play (clean), mean rho over 10 fold-repeats (`b1/fdn.log`, `b1/fdn-decolour.log`):

| Arm | rho_sp | colour removed |
|---|---|---|
| colours | 0.711 | −0.301 |
| small | 0.857 | 0.599 |
| **big** | **0.871** | **0.678** |
| frozen a1 / a2 | 0.813 / 0.775 | 0.645 / 0.558 |
| ft a1 / a2 | 0.828 / 0.828 | 0.614 / 0.639 |
| ft0 a1 / a2 | 0.811 / 0.832 | 0.586 / 0.635 |

- Pretraining adds nothing on FDN (ft ≈ ft0); only ~250 cards.
- `rho_17l` of FDN-self-play-fitted predictions against 17Lands is 0.06–0.16 for every arm: the clean target itself disagrees with humans.
- Small copies of the summaries: `results/summary.md`. Full outputs: `mtg/data.nosync/card2vec/b1/`.

## Verdict
Structure learning is real but small: fine-tuned a2 is the best encoder and pretraining matters once fine-tuned (+0.09 over random init on
17Lands), but it only ties the token bag, and with colour removed it is an exact tie. On the clean FDN target the bag wins. The colour
result (colour alone 0.71 on self-play, ~0.08 vs humans) showed the clean target mostly measures the heuristic's own play skill by colour,
which led to the colour check and then the blue diagnosis.

## Next
- [2026-12-20-mtg-heur-blue-diagnosis](../2026-12-20-mtg-heur-blue-diagnosis/README.md) (colour win rates vs 17Lands, by player) → user: "we basically need to focus on the player in order
  to improve everything else" (2026-12-20 10:05 local); card2vec parked until a better player gives better clean targets.
- Untried: many-set self-play targets (needs user OK + PC time), Cardsformer-style game-effect objective, encoder inside the nets.
- Do not compare encoders against baselines that lack colour; do not treat FDN heuristic self-play values as a clean measure of card quality.

## Sources
- Certain: `mtg/data.nosync/runs/c2v-b1/*`, `mtg/data.nosync/card2vec/b1/*.log|*.json|*.done`, `b1/a2/log.jsonl`, `b1-steps.json`,
  commit `59b5c60`.
- Session transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`: user messages 2026-12-20 07:00 and 14:13 UTC; plan 14:22 UTC; results
  report 17:28 UTC (local = UTC−5). Paired intervals and set win counts are quoted from that report.
- Confidence: high for tables (read from logs); medium for the paired statistics (in-session, not recomputed).
