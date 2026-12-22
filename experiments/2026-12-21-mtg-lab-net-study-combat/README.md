---
id: 2026-12-21-mtg-lab-net-study-combat
title: Combat inputs - feed the play net computed fight facts or raw creature bytes?
area: mtg
kind: probe
status: stopped
started: 2026-12-21 19:50
ended: 2026-12-22 00:29
machine: mac
asked_by: agent
recorded: reconstructed (lab queue logs, combat fit.jsonl, mtg/research/bridge2/04-net-study.md; see Sources)
related: [2026-12-21-mtg-lab-net-study, 2026-12-21-mtg-lab-extensibility]
---

## Question
c08 often cannot tell two attack/block options apart (identical inputs, different fights). Should the next net's move inputs carry
computed fight facts (who dies, damage stopped), or are the bytes of both creatures enough if trained longer/bigger? Added at
19:42 local by the session running the bridge2 study (rule 6 of the net study), following the user's request to find what limits
the nets (c33f5133, 18:06 local).

## Setup
- Code: `mtg/tools/net_study_combat.py` (`values`, `fit`), `mtg/tools/combat_choices.py`; both uncommitted when recorded, snapshots in `code/`.
- Data: `lab/sp-c08` (20,000 c08 games) + hold-out `lab/net-study/hold-c08`, with `mtg-play extras` token arrays; per-chunk values in
  `lab/net-study/combat/*.npz` (big, not copied).
- Steps (`code/queue-steps/`): GPU `044-netstudy-combat-a-values`, `044-netstudy-combat-b-fit1` (12 min), `045-netstudy-combat-fit2`
  (attacks), queued `045-netstudy-combat-fit3` (blocks @), `046-netstudy-combat-fit4`.
- Arms (inputs of a move): today / + creature bytes / + computed facts (/ both, / ablations "+no-dies", "+no-worth"); 18,000
  training games, 3 seeds, 5,000 test games. Gain = win-rate points per player and game of a small policy step, judged by value nets
  and by results. No phase-AI arm (offline).

## Decision rule
Rule 6 (fixed before its runs; written into 04-net-study.md at 20:05 when block rows had been read but no attack rows):
if a net told what the fight does beats a net given the bytes of both creatures by more than the paired interval, feed the facts.
If not, the bytes are enough. If six times the training or a bigger net closes the gap for the bytes, the facts only save time.

## Results

| Inputs of a move | Blocks, by value nets | Blocks, by results | Attacks, by value nets | Attacks, by results |
|---|---|---|---|---|
| today | +0.26 [0.17, 0.35] | +0.33 [0.10, 0.56] | +0.41 [0.33, 0.51] | +0.10 [-0.15, 0.35] |
| + creature bytes | +0.68 [0.48, 0.89] | +0.74 [0.39, 1.11] | +0.45 [0.33, 0.58] | +0.06 [-0.23, 0.35] |
| + computed facts | **+1.57 [1.28, 1.83]** | **+1.79 [1.33, 2.27]** | **+1.25 [1.10, 1.41]** | **+0.79 [0.45, 1.15]** |

**Correction, 21:00: these gains are for a player that draws its moves, and part of them is only "less random".** c08 merely made less
random gains too, and the player that takes its top move gets nothing from that. Attacks scored again at the same step size (mean KL
0.02 over attack decisions, 5,000 test games, 3 seeds; `code/scratch/combat_top.py`), points of win rate per player and game:

| Scores learned from | Drawn moves, by value nets | Top-move player, by value nets | Top-move player, by results |
|---|---|---|---|
| c08 less random (nothing learned) | +0.55 [0.46, 0.63] | 0 | 0 |
| today | +0.57 [0.43, 0.72] | +0.42 [0.18, 0.69] | +0.29 [-0.58, 1.08] |
| + creature bytes | +0.54 [0.36, 0.72] | +0.50 [0.25, 0.76] | +0.27 [-0.56, 1.07] |
| + computed facts | +1.29 [1.14, 1.47] | **+1.05 [0.81, 1.29]** | +0.61 [-0.20, 1.41] |

Blocks have to be fitted again for this (the first runs did not keep the scores); queued.

All rows per seed: `results/fit.jsonl` (copied from `mtg/data.nosync/lab/net-study/combat/fit.jsonl`).

## Verdict
Facts beat bytes by well over the interval for both blocks and attacks: feed computed fight facts. Whether longer training or a
bigger net closes the gap for bytes (the "facts only save time" clause) was still queued (fit3, fit4). Caveat: all games are in the
cut-down combat (attack with nobody/one/everybody, one blocker per attacker), see the extensibility record.

## Next
**Dropped on 2026-12-22.** The user replaced the joint draft, build and play plan with "play first, alone": a floor of basic rules, and the net only at
decisions that matter. The waiting steps (longer and larger fits) test the old net or plan and were taken out of the queue (kept in `dropped-*` next to it).

Queued at pause: `045-netstudy-combat-fit3`, `046-netstudy-combat-fit4`. Related engine change already landed in the main session:
commit `8f6bbd0` "mtg play: combat declared one creature at a time, with what each fight comes to as inputs".

## Sources
- Certain: `mtg/data.nosync/lab/queue/gpu/*netstudy-combat*` logs/.done, `lab/net-study/combat/fit.jsonl`.
- Table and rule: `mtg/research/bridge2/04-net-study.md` (untracked, 20:30 notes). Link to `8f6bbd0` inferred from its commit message.
