# LOO

Baseline arm `full`, seeds [1, 2, 3], threshold `value_ce:0.005` (pre-registered).

References: score-only logistic value CE 1.1815 on 316710 test records.

Low-overlap subset: 500 of 2000 test games (card-overlap score <= 0.3631, the 0.25 quantile; test game score = mean over its distinct card identities of the fraction of training games (uid%20!=0) containing that identity; subset = games with score <= the quantile).

| arm | value_ce | policy_ce | policy_acc | score_mse | loss | value_ce_minus_score | value_ce_cards_x0_5 | policy_ce_cards_x0_5 | value_ce_low_overlap | policy_ce_low_overlap | decision |
|---|---|---|---|---|---|---|---|---|---|---|---|
| full | 1.0955 | 1.2511 | 0.3694 | 0.0080 | 2.3486 | -0.0860 | 1.0889 | 1.2509 | 1.0848 | 1.2540 | baseline |
| minus_F1-dropout | 1.1346 (Δ +0.0391 ± 0.0053) | 1.2522 (Δ +0.0011 ± 0.0009) | 0.3665 (Δ -0.0029 ± 0.0044) | 0.0087 (Δ +0.0006 ± 0.0002) | 2.3889 (Δ +0.0403 ± 0.0062) | -0.0469 (Δ +0.0391 ± 0.0053) | 1.0975 (Δ +0.0086 ± 0.0099) | 1.2516 (Δ +0.0007 ± 0.0008) | 1.1262 (Δ +0.0415 ± 0.0079) | 1.2552 (Δ +0.0012 ± 0.0010) | keep |
| minus_I3-small-net | 1.1086 (Δ +0.0131 ± 0.0078) | 1.2517 (Δ +0.0006 ± 0.0008) | 0.3673 (Δ -0.0021 ± 0.0006) | 0.0082 (Δ +0.0002 ± 0.0001) | 2.3623 (Δ +0.0137 ± 0.0087) | -0.0729 (Δ +0.0131 ± 0.0078) | 1.1010 (Δ +0.0122 ± 0.0095) | 1.2516 (Δ +0.0007 ± 0.0007) | 1.0951 (Δ +0.0104 ± 0.0051) | 1.2546 (Δ +0.0007 ± 0.0010) | panel-regressed |

Per-seed paired differences in `value_ce` (arm - baseline):

- minus_F1-dropout: +0.0368, +0.0395, +0.0410
- minus_I3-small-net: +0.0167, +0.0119, +0.0107

Raw policy vs random (panel, first seed): utility mean ± 95% CI

- full: 0.6584 ± 0.0261 (win share 0.68875)
- minus_F1-dropout: 0.6519 ± 0.0309 (win share 0.68375)
- minus_I3-small-net: 0.6139 ± 0.0293 (win share 0.64)
