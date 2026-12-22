---
id: 2026-12-21-mtg-lab-net-study
title: Is the play net too small, or are its inputs the limit? (offline fits on c08 self-play)
area: mtg
kind: probe
status: stopped
started: 2026-12-21 18:37
ended: 2026-12-22 00:29
machine: mac
asked_by: user
recorded: reconstructed (lab queue logs, net-study results.jsonl, mtg/research/bridge2/04-net-study.md draft; see Sources)
related: [2026-12-21-mtg-lab-net-study-combat, 2026-12-21-mtg-lab-ppo-noise]
---

## Question
Would a bigger play net, extra training targets, card text instead of ids, or richer inputs (a list of objects) help, or is the
size of c08's 256x6 MLP not what holds it back? Directly asks the user's "can we try bigger nets, more training, etc or is a paradigm
shift needed?" (2026-12-21 18:06 local, session c33f5133).

## Setup
- Code (uncommitted when recorded; snapshots in `code/`): `mtg/tools/net_study.py` (fits value/policy nets from logged games;
  `base`, `run --batch`), `net_study_adv.py`, `net_study_aux.py`, `net_study_blocks.py`, `net_study_tokens.py`. Batch specs
  `mtg/data.nosync/lab/net-study/batches/*.json` copied to `code/batches/`. Committed: `gen_selfplay.py`, `mtg-play extras` (`7000577`).
- Data: c08 against itself. Training: `mtg/data.nosync/lab/sp-c08/c000-c017` (18,000 games). Choice of the stopping point:
  `lab/net-study/hold-c08/c000` (1,000 games). Test: `sp-c08/c018-c019` + `hold-c08/c001-c002` (4,000 games, 322,475 decisions).
  (`hold-c08`: `cpu/022-netstudy-hold-3k` + `022-netstudy-hold-4-extras`.) Recipe search (r1-r4): `sp-c08/c000-c007` only.
- Steps (`code/queue-steps/`, GPU lane): `050-netstudy-smoke1` (rc 1: empty id list, fixed), `050-netstudy-smoke2`, `050-netstudy-r1a`,
  `050-netstudy-r2a`, `045-netstudy-r3a`, `045-netstudy-base`, `045-netstudy-v1a`, `045-netstudy-a2`; CPU data steps above.
- Arms: value nets 128x2 (2.0M), 256x6 (3.3M), 1024x12 (31M) at 2k/5k/10k/18k games; c08 fine-tunes (r1); entity/dense inputs with
  aux targets (r2); policy distillation of c08 at various lr (r3); a2 half-data controls. Baseline: c08's own value head and the
  run's earlier nets (`base`). No phase-AI arm (offline fits).

## Decision rule
Written before the main runs (19:00 local), `04-net-study.md`:
1. Value net size: 512/1024 wide or 12 blocks must beat 256x6 on test games at 18,000 games by more than the paired 95% interval.
2. Policy size: a net 1/4 the size or less with KL <= 0.02 from c08 that plays within c08's arena interval => size is not the limit.
3. Extra targets go in if they beat the plain value by more than the paired interval at equal games.
4. If dropping free per-card vectors costs nothing beyond the interval, one net can serve many sets.
5. If a net that sees a list of objects beats the best MLP on value by more than the paired interval, inputs are the lever.
7. The net that learns more about which move beats c08's average choice, from the same games, is the better one to train on.
(Rule 6, fight facts vs bytes, is in `2026-12-21-mtg-lab-net-study-combat`.)

## Results
Explained variance of the final result on the test games (95% paired intervals in the doc):

| Training games | 128x2 (2.0M) | 256x6 (3.3M) | 1024x12 (31M) |
|---|---|---|---|
| 2,000 | 0.345 | 0.341 | 0.346 |
| 5,000 | 0.374 | 0.372 | 0.374 |
| 10,000 | 0.389 | 0.390 | 0.392 |
| 18,000 | 0.400 | (running) | (queued) |

- c08's own value head: EV 0.314 [0.300, 0.329]; earlier run nets (`base`): i00000 0.250, i00410 0.294, i01050 0.307, i01500 0.313.
  A 256x6 net trained on only 2,000 games beats c08's head by +0.027 [0.018, 0.036].
- Ten times the weights buy +0.001 to +0.005 EV; twice the games buy about +0.015.
- r2 (entities + aux targets): test EV 0.363 (ents, drop 0.6) vs 0.344 (dense) at 2.8M/0.41M params.
- r3 policy distillation of c08: best test KL 0.139, agreement 0.851 (lr 3e-3 cosine).
- In 14.3% of c08's block decisions the chosen move has an exact input look-alike with a different fight; always taking the better
  one is worth +0.94 points per player and game [+0.52, +1.41] (23,000 games, 110,725 block decisions).
- All fits: `results/results.jsonl`, `results/base.json` (copied from `mtg/data.nosync/lab/net-study/`).

## Verdict
Rule 1 (so far): size does not pay - 15x the weights are within ~0.005 EV, while more games do. Extra targets gained nothing in the
first try (5,000 games: 0.3634 with, 0.3631 without). Value heads are under-trained relative to what the data allows. Rules 2-5 and 7 are not settled: the policy-size and input batches were still
queued or running. Unverified: these are offline fits, not arena strength.

## Next
**Dropped on 2026-12-22.** The user replaced the joint draft, build and play plan with "play first, alone": a floor of basic rules, and the net only at
decisions that matter. The waiting steps (longer rollouts, bigger value nets) test the old net or plan and were taken out of the queue (kept in `dropped-*` next to it).

Running/queued at pause (~20:33 local): GPU `044-netstudy-p1a` (in progress), `046-netstudy-r4a`, `046-netstudy-v1b`,
`049-netstudy-d1a`, `049-netstudy-v2a`; CPU `045-netstudy-roll-1/2`, `050-netstudy-roll-3/4/5-extras` (rollout data).
Do not try "just a bigger MLP" again without new inputs; see the combat record for the input lever.

## Sources
- Certain: `mtg/data.nosync/lab/queue/gpu/*netstudy*` and `cpu/022-*` logs/.done; `lab/net-study/results.jsonl`, `base.json`.
- Table and rules from `mtg/research/bridge2/04-net-study.md` (untracked working notes of 20:30; "to be rewritten").
- Why: transcript `c33f5133-...jsonl` first user message.
