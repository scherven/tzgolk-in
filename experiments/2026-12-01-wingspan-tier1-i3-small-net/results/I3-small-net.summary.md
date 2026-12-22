# I3-small-net

Baseline arm `base`, seeds [1, 2, 3], threshold `value_ce:-0.005` (pre-registered).

References: score-only logistic value CE 1.1815 on 316710 test records.

Low-overlap subset: 500 of 2000 test games (card-overlap score <= 0.3631, the 0.25 quantile; test game score = mean over its distinct card identities of the fraction of training games (uid%20!=0) containing that identity; subset = games with score <= the quantile).

| arm | value_ce | policy_ce | policy_acc | score_mse | loss | value_ce_minus_score | value_ce_cards_x0_5 | policy_ce_cards_x0_5 | value_ce_low_overlap | policy_ce_low_overlap | decision |
|---|---|---|---|---|---|---|---|---|---|---|---|
| base | 1.1086 | 1.2517 | 0.3673 | 0.0082 | 2.3623 | -0.0729 | 1.1010 | 1.2516 | 1.0951 | 1.2546 | baseline |
| w128b3 | 1.0955 (Δ -0.0131 ± 0.0078) | 1.2511 (Δ -0.0006 ± 0.0008) | 0.3694 (Δ +0.0021 ± 0.0006) | 0.0080 (Δ -0.0002 ± 0.0001) | 2.3486 (Δ -0.0137 ± 0.0087) | -0.0860 (Δ -0.0131 ± 0.0078) | 1.0889 (Δ -0.0122 ± 0.0095) | 1.2509 (Δ -0.0007 ± 0.0007) | 1.0848 (Δ -0.0104 ± 0.0051) | 1.2540 (Δ -0.0007 ± 0.0010) | keep |

Per-seed paired differences in `value_ce` (arm - baseline):

- w128b3: -0.0167, -0.0119, -0.0107

Raw policy vs random (panel, first seed): utility mean ± 95% CI

- base: 0.6139 ± 0.0293 (win share 0.64)
- w128b3: 0.6584 ± 0.0261 (win share 0.68875)
