# V1c-early-stop

Baseline arm `base`, seeds [1, 2, 3], threshold `value_ce:-0.01` (pre-registered).

References: score-only logistic value CE 1.1815 on 316710 test records.

Low-overlap subset: 500 of 2000 test games (card-overlap score <= 0.3631, the 0.25 quantile; test game score = mean over its distinct card identities of the fraction of training games (uid%20!=0) containing that identity; subset = games with score <= the quantile).

| arm | value_ce | policy_ce | policy_acc | score_mse | loss | value_ce_minus_score | value_ce_cards_x0_5 | policy_ce_cards_x0_5 | value_ce_low_overlap | policy_ce_low_overlap | decision |
|---|---|---|---|---|---|---|---|---|---|---|---|
| base | 1.1086 | 1.2517 | 0.3673 | 0.0082 | 2.3623 | -0.0729 | 1.1010 | 1.2516 | 1.0951 | 1.2546 | baseline |
| nofloor | 1.1086 (Δ +0.0000 ± 0.0000, mixed) | 1.2517 (Δ +0.0000 ± 0.0000, mixed) | 0.3673 (Δ +0.0000 ± 0.0000, mixed) | 0.0082 (Δ +0.0000 ± 0.0000, mixed) | 2.3623 (Δ +0.0000 ± 0.0000, mixed) | -0.0729 (Δ +0.0000 ± 0.0000, mixed) | 1.1010 (Δ +0.0000 ± 0.0000, mixed) | 1.2516 (Δ +0.0000 ± 0.0000, mixed) | 1.0951 (Δ +0.0000 ± 0.0000, mixed) | 1.2546 (Δ +0.0000 ± 0.0000, mixed) | mixed-sign |
| perhead | 1.1089 (Δ +0.0003 ± 0.0129, mixed) | 1.2513 (Δ -0.0004 ± 0.0008, mixed) | 0.3682 (Δ +0.0009 ± 0.0021, mixed) | 0.0082 (Δ -0.0000 ± 0.0001, mixed) | 2.3622 (Δ -0.0001 ± 0.0130, mixed) | -0.0726 (Δ +0.0003 ± 0.0129, mixed) | 1.0995 (Δ -0.0015 ± 0.0103, mixed) | 1.2512 (Δ -0.0004 ± 0.0008, mixed) | 1.0991 (Δ +0.0039 ± 0.0152, mixed) | 1.2542 (Δ -0.0004 ± 0.0010, mixed) | mixed-sign |

Per-seed paired differences in `value_ce` (arm - baseline):

- nofloor: +0.0000, +0.0000, +0.0000
- perhead: -0.0047, +0.0057, +0.0000

Raw policy vs random (panel, first seed): utility mean ± 95% CI

- base: 0.6139 ± 0.0293 (win share 0.64)
- nofloor: 0.6139 ± 0.0293 (win share 0.64)
- perhead: 0.7816 ± 0.0227 (win share 0.81625)
