# F1-dropout

Baseline arm `base`, seeds [1, 2, 3], threshold `value_ce:-0.01` (pre-registered).

References: score-only logistic value CE 1.1815 on 316710 test records.

Low-overlap subset: 500 of 2000 test games (card-overlap score <= 0.3631, the 0.25 quantile; test game score = mean over its distinct card identities of the fraction of training games (uid%20!=0) containing that identity; subset = games with score <= the quantile).

| arm | value_ce | policy_ce | policy_acc | score_mse | loss | value_ce_minus_score | value_ce_cards_x0_5 | policy_ce_cards_x0_5 | value_ce_low_overlap | policy_ce_low_overlap | decision |
|---|---|---|---|---|---|---|---|---|---|---|---|
| base | 1.1426 | 1.2524 | 0.3654 | 0.0087 | 2.3972 | -0.0389 | 1.1061 | 1.2520 | 1.1323 | 1.2554 | baseline |
| rescale | 1.1086 (Δ -0.0340 ± 0.0041) | 1.2517 (Δ -0.0007 ± 0.0005) | 0.3673 (Δ +0.0019 ± 0.0027) | 0.0082 (Δ -0.0005 ± 0.0001) | 2.3623 (Δ -0.0349 ± 0.0044) | -0.0729 (Δ -0.0340 ± 0.0041) | 1.1010 (Δ -0.0050 ± 0.0032) | 1.2516 (Δ -0.0005 ± 0.0004) | 1.0951 (Δ -0.0372 ± 0.0139) | 1.2546 (Δ -0.0008 ± 0.0007) | keep |
| random | 1.1332 (Δ -0.0094 ± 0.0067) | 1.2527 (Δ +0.0003 ± 0.0009, mixed) | 0.3660 (Δ +0.0007 ± 0.0032, mixed) | 0.0086 (Δ -0.0001 ± 0.0002) | 2.3880 (Δ -0.0092 ± 0.0076) | -0.0483 (Δ -0.0094 ± 0.0067) | 1.1147 (Δ +0.0086 ± 0.0088) | 1.2525 (Δ +0.0005 ± 0.0009) | 1.1226 (Δ -0.0097 ± 0.0060) | 1.2557 (Δ +0.0003 ± 0.0009, mixed) | no-gain |

Per-seed paired differences in `value_ce` (arm - baseline):

- rescale: -0.0321, -0.0348, -0.0351
- random: -0.0125, -0.0074, -0.0084

Raw policy vs random (panel, first seed): utility mean ± 95% CI

- base: 0.6298 ± 0.0286 (win share 0.65625)
- rescale: 0.6139 ± 0.0293 (win share 0.64)
- random: 0.6663 ± 0.0281 (win share 0.700625)
