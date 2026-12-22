---
id: 2026-12-02-wingspan-n1-training-knobs
title: Night N1/N5: one training knob at a time on the Tier-1 stack (steps, LR, WD, value weight, dropout, batch, size, games)
area: wingspan
kind: test
status: done
started: 2026-12-02 ~00:30
ended: 2026-12-02 13:51
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-01-wingspan-tier1-loo-reference, 2026-12-02-wingspan-n2-teacher-reservoir]
---

<!-- wingspan-backfill -->

## Question

Before the first real run, which training hyperparameters matter? The user: "it's night time again, so think of any other hyperparameters you want to experiment with; in ~24 hours I want to start the real training." (2026-12-02 00:19 local). N5 followed up the two N1 arms that went the right way (dropout 0.7, w64b2).

## Setup

- `tools/queue_night.py cpu|gpu` (`f4aae22`), `tools/ab_train.py`; on the Tier-1 stack (rescale, w128b3), `d_roll_v1`, paired seeds 1–3; each arm changes one knob. Output `data.nosync/experiments/night/{N1-train,N5-carddrop}/`. Logged commits `98c2bf8`.

## Decision rule

Tier-1 rule: all seeds same sign and mean beyond δ (value CE), panel not regressed.

## Results

### N1

| entry | flag | metric | result (mean ± 95%) | per seed | panel utility | threshold | decision |
|---|---|---|---|---|---|---|---|
| `N1-train:base` | — | test value_ce | 1.0952 ± 0.0032 | 1.0967, 1.0947, 1.0943 |  | value_ce:-0.01 | baseline |
| `N1-train:steps1500` | `--steps 1500` | test value_ce (arm - baseline) | 0.0089 ± 0.0035 | 0.0077, 0.0104, 0.0085 |  | value_ce:-0.01 | mixed-sign |
| `N1-train:steps6000` | `--steps 6000` | test value_ce (arm - baseline) | 0.0084 ± 0.0055 | 0.0089, 0.0103, 0.006 |  | value_ce:-0.01 | mixed-sign |
| `N1-train:steps12000` | `--steps 12000` | test value_ce (arm - baseline) | 0.0359 ± 0.0207 | 0.0294, 0.0453, 0.0331 |  | value_ce:-0.01 | mixed-sign |
| `N1-train:lr1e-4` | `--lr 1e-4` | test value_ce (arm - baseline) | 0.0039 ± 0.0027 | 0.0035, 0.0051, 0.0031 |  | value_ce:-0.01 | mixed-sign |
| `N1-train:lr1e-3` | `--lr 1e-3` | test value_ce (arm - baseline) | 0.018 ± 0.007 | 0.0211, 0.0175, 0.0155 |  | value_ce:-0.01 | mixed-sign |
| `N1-train:wd1e-3` | `--wd 0.001` | test value_ce (arm - baseline) | 0.0001 ± 0.0024 | -0.001, 0.001, 0.0004 |  | value_ce:-0.01 | mixed-sign |
| `N1-train:wd0.1` | `--wd 0.1` | test value_ce (arm - baseline) | 0.0027 ± 0.0074 | 0.0001, 0.0059, 0.002 |  | value_ce:-0.01 | mixed-sign |
| `N1-train:vw0.25` | `--value-weight 0.25` | test value_ce (arm - baseline) | -0.0015 ± 0.001 | -0.0013, -0.002, -0.0012 |  | value_ce:-0.01 | no-gain |
| `N1-train:vw1` | `--value-weight 1.0` | test value_ce (arm - baseline) | 0.0025 ± 0.0059 | 0.0006, 0.0052, 0.0017 |  | value_ce:-0.01 | mixed-sign |
| `N1-train:drop0.3` | `--card-drop 0.3` | test value_ce (arm - baseline) | 0.024 ± 0.0042 | 0.0254, 0.0245, 0.0221 |  | value_ce:-0.01 | mixed-sign |
| `N1-train:drop0.7` | `--card-drop 0.7` | test value_ce (arm - baseline) | -0.0087 ± 0.0014 | -0.0093, -0.0087, -0.0082 |  | value_ce:-0.01 | no-gain |
| `N1-train:batch2048` | `--batch 2048` | test value_ce (arm - baseline) | 0.0066 ± 0.0043 | 0.0048, 0.0083, 0.0066 |  | value_ce:-0.01 | mixed-sign |
| `N1-train:w64b2` | `--width 64 --blocks 2` | test value_ce (arm - baseline) | -0.0028 ± 0.0006 | -0.0029, -0.0026, -0.0031 |  | value_ce:-0.01 | no-gain |
| `N1-train:w96b2` | `--width 96 --blocks 2` | test value_ce (arm - baseline) | -0.0005 ± 0.0023 | -0.0012, 0.0006, -0.0007 |  | value_ce:-0.01 | mixed-sign |
| `N1-train:w192b3` | `--width 192 --blocks 3` | test value_ce (arm - baseline) | 0.0057 ± 0.0049 | 0.0053, 0.0079, 0.0039 |  | value_ce:-0.01 | mixed-sign |
| `N1-train:games5k` | `--window-games 5000` | test value_ce (arm - baseline) | 0.1073 ± 0.0265 | 0.1184, 0.097, 0.1064 |  | value_ce:-0.01 | mixed-sign |
| `N1-train:games10k` | `--window-games 10000` | test value_ce (arm - baseline) | 0.0413 ± 0.0018 | 0.0409, 0.041, 0.0422 |  | value_ce:-0.01 | mixed-sign |

### N5

| entry | flag | metric | result (mean ± 95%) | per seed | panel utility | threshold | decision |
|---|---|---|---|---|---|---|---|
| `N5-carddrop:base` | — | test value_ce | 1.0935 ± 0.0044 | 1.0955, 1.092, 1.093 |  | value_ce:-0.01 | baseline |
| `N5-carddrop:drop0.7` | `--card-drop 0.7` | test value_ce (arm - baseline) | -0.0063 ± 0.004 | -0.0081, -0.005, -0.0057 |  | value_ce:-0.01 | no-gain |
| `N5-carddrop:drop0.8` | `--card-drop 0.8` | test value_ce (arm - baseline) | -0.0034 ± 0.0032 | -0.0046, -0.002, -0.0036 |  | value_ce:-0.01 | no-gain |
| `N5-carddrop:drop0.9` | `--card-drop 0.9` | test value_ce (arm - baseline) | 0.0039 ± 0.0045 | 0.002, 0.0056, 0.004 |  | value_ce:-0.01 | mixed-sign |
| `N5-carddrop:drop0.7-w64b2` | `--card-drop 0.7 --width 64 --blocks 2` | test value_ce (arm - baseline) | -0.0029 ± 0.0057 | -0.0054, -0.0009, -0.0024 |  | value_ce:-0.01 | no-gain |

Full tables: `results/N1-train.summary.md`, `results/N5-carddrop.summary.md`.

## Verdict

Nothing reached the threshold. Most arms were mixed-sign; the only consistent gains (dropout 0.7: −0.009; w64b2: −0.003; value weight 0.25: −0.0015) were below δ. Fewer games (5k/10k) were clearly worse, i.e. data is what matters. The user then asked: "do you think these tests are too flaky / the effects are too small to actually tell anything" (2026-12-02 16:22). The retrospective files most of N1 under "within noise".

## Next

v2a took card_drop 0.7 (the best N1/N5 direction) and kept w128b3. In hindsight (`wingspan/RETROSPECTIVE.md` §2), this tuned the bottom of the stack (optimiser, net) while the objective was never tested.

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `N1-train:*`, `N5-carddrop:*`. Certain.
- session transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/f60224c7-81bb-4732-b400-e4a84e212a60.jsonl` (2026-12-02 00:19, 16:22 local).

