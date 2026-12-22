---
id: 2026-12-19-mtg-card2vec-a1
title: card2vec trial a1 — masked-tree + attribute pretraining over phase card trees, probed leave-one-set-out on 17Lands GIH
area: mtg
kind: probe
status: done
started: 2026-12-19 16:26
ended: 2026-12-19 18:04
machine: mac
asked_by: user
recorded: reconstructed (run folder runs/c2v-a1, card2vec/a1 outputs, commits, session 4a81ad7f; see Sources)
related: [2026-12-19-mtg-card2vec-research, 2026-12-20-mtg-card2vec-b1, 2026-12-19-mtg-text-fit-17l]
---

## Question
Does a card encoder pretrained only on phase's parsed card trees (no human data) produce vectors that carry card *strength* better than the
existing hand features ("small") or the bag of tree tokens ("big")? User: "Any experiments we can run today?" (2026-12-19 15:49 local) →
"yeah we can try it" (16:11). If yes, card2vec becomes the card input for the draft/play nets and the path to unseen sets and cubes.

## Setup
- Code: commit `94d1823` `mtg/tools/card2vec.py` (4-layer, d=256 transformer over flattened phase trees; numbers as token + scaled value;
  objectives: masked tokens/sub-trees "mlm", mana value "mv", colours, types, P/T) and `mtg/tools/text_fit17l.py --emb`; memory fixes
  `4184fb9` (GPU cap, cache emptied each step, 192-token cap, batch 64) and `37188ac` (GPU cap 0.4, `--debug-mem`).
- Job: trainctl job `c2v-a1` = `mtg/tools/lab_job.py mtg/data.nosync/card2vec/a1-steps.json` (step file copied to `code/a1-steps.json`):
  1. `card2vec.py {out}/model --epochs 15` on all 36,409 phase cards (MPS).
  2. `text_fit17l.py --sets all --out probe.json --emb trained=… --emb random=… --kinds small,big,trained,random,small+trained,small+random`.
- Probe: ridge regression, each of 37 17Lands sets (incl. Powered Cube) held out in turn, inner CV over groups of sets for lambda; target =
  17Lands GIH WR (yardstick only, never used by agents). Extra score on cards new to the held-out set (reprints excluded).
- Baselines: untrained encoder of the same shape ("random"), small hand features, bag of tree tokens; rules2 rho printed per set.
- Cost: training 15 epochs ≈ 52 min (2.5 min/epoch once the GPU was free); probe ≈ 9.5 min.
- Failed first launch: `card2vec/a1/train-failed.log` — MPS out of memory (cache grew ~1 GB per batch shape to 16 GB, Mac swapped ~20 min);
  relaunched 17:03 after the memory fixes.

## Decision rule
none set explicitly; the implied bar was "trained beats random, and small+trained beats big".

## Results
Leave-one-set-out mean Spearman rho vs 17Lands GIH WR, 37 sets (from `card2vec/a1/probe.json`, recomputed for this record):

| Features | mean rho | mean rho, new cards only |
|---|---|---|
| small (hand features) | 0.363 | 0.366 |
| big (bag of tree tokens) | **0.439** | 0.438 |
| trained a1 vectors | 0.366 | 0.363 |
| random-init encoder | 0.371 | 0.366 |
| small + trained | 0.436 | 0.434 |
| small + random | 0.432 | 0.431 |

- Paired over sets: trained − random = −0.005 [−0.019, +0.010]; small+trained − big = −0.003 (tie). (Paired CIs from the session report.)
- By class: instants/sorceries weakest (≈0.25 vectors vs 0.39 bag); lands near 0 for every feature set.
- Training curve (`card2vec/a1/model/log.jsonl`): mlm loss 4.20 → 0.59; mana-value accuracy 0.25 → 0.52 over 15 epochs.
- Neighbours (`model/neighbours.txt`) are functional after training: Llanowar Elves → Elvish Mystic, Fyndhorn Elves; Pacifism → Luminous
  Bonds; Doom Blade → Cast Down; Wrath of God → Day of Judgment; untrained puts Giant Growth next to Shrink/Disorient.
- Small copies: `results/probe-means.md`, `results/train-log.jsonl`, `results/neighbours.txt`. Full data: `mtg/data.nosync/card2vec/a1/`.

## Verdict
Fails the implied bar: pretraining on structure learns *what a card does* (good neighbours) but a linear probe on frozen vectors recovers no
more *value* than an untrained encoder, and nothing beyond the token bag. Reprint leakage is not inflating scores (new-card rho is the same).

## Next
- [2026-12-20-mtg-card2vec-b1](../2026-12-20-mtg-card2vec-b1/README.md): fine-tuning instead of frozen probes, a per-ability encoder (a2),
  colour controls.
- MPS lesson: cap GPU memory and empty the cache each step, or the 24 GB Mac swaps.
- Do not re-run frozen-vector linear probes of structure-only objectives expecting value; they need a value-bearing signal.

## Sources
- Certain: `mtg/data.nosync/runs/c2v-a1/{config,log,status}.json(l)`, `mtg/data.nosync/card2vec/a1/{train.log,train-failed.log,probe.log,
  probe.json,model/log.jsonl,model/neighbours.txt}`, commits above.
- Session transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl` (user messages 20:49, 21:11 UTC; reports 22:06, 23:06 UTC on
  2026-12-19; local = UTC−5); memory note `card2vec-trial.md`.
- Confidence: high; the paired intervals are quoted from the session's report (computed in-session, not recomputed here).
