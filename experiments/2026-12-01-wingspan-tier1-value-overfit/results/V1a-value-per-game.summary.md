# V1a-value-per-game

Baseline arm `base`, seeds [1, 2, 3], threshold `value_ce:-0.01` (pre-registered).

References: score-only logistic value CE 1.1815 on 316710 test records.

Low-overlap subset: 500 of 2000 test games (card-overlap score <= 0.3631, the 0.25 quantile; test game score = mean over its distinct card identities of the fraction of training games (uid%20!=0) containing that identity; subset = games with score <= the quantile).

| arm | value_ce | policy_ce | policy_acc | score_mse | loss | value_ce_minus_score | value_ce_cards_x0_5 | policy_ce_cards_x0_5 | value_ce_low_overlap | policy_ce_low_overlap | decision |
|---|---|---|---|---|---|---|---|---|---|---|---|
| base | 1.1086 | 1.2517 | 0.3673 | 0.0082 | 2.3623 | -0.0729 | 1.1010 | 1.2516 | 1.0951 | 1.2546 | baseline |
| pergame | 1.1092 (Δ +0.0006 ± 0.0022) | 1.2517 (Δ -0.0000 ± 0.0001, mixed) | 0.3677 (Δ +0.0004 ± 0.0007) | 0.0082 (Δ -0.0000 ± 0.0000, mixed) | 2.3630 (Δ +0.0006 ± 0.0021) | -0.0722 (Δ +0.0006 ± 0.0022) | 1.1020 (Δ +0.0010 ± 0.0010) | 1.2516 (Δ +0.0000 ± 0.0001, mixed) | 1.0963 (Δ +0.0012 ± 0.0074, mixed) | 1.2546 (Δ -0.0000 ± 0.0001, mixed) | mixed-sign |
| k16 | 1.1354 (Δ +0.0268 ± 0.0160) | 1.2511 (Δ -0.0006 ± 0.0011) | 0.3701 (Δ +0.0028 ± 0.0031) | 0.0086 (Δ +0.0003 ± 0.0002) | 2.3886 (Δ +0.0262 ± 0.0170) | -0.0461 (Δ +0.0268 ± 0.0160) | 1.1245 (Δ +0.0235 ± 0.0149) | 1.2509 (Δ -0.0006 ± 0.0011) | 1.1212 (Δ +0.0261 ± 0.0156) | 1.2540 (Δ -0.0007 ± 0.0012) | mixed-sign |

Per-seed paired differences in `value_ce` (arm - baseline):

- pergame: +0.0001, +0.0017, +0.0001
- k16: +0.0199, +0.0327, +0.0278

Raw policy vs random (panel, first seed): utility mean ± 95% CI

- base: 0.6139 ± 0.0293 (win share 0.64)
- pergame: 0.5931 ± 0.0304 (win share 0.618125)
- k16: 0.7108 ± 0.0287 (win share 0.741875)
