# c2v-b1 summaries (copied from the step logs in mtg/data.nosync/card2vec/b1/)

## fdn (FDN heuristic self-play GIH, 5-fold x 2 repeats; rho_sp = vs self-play target, rho_17l = same predictions vs 17Lands)
| arm | rho_sp | rho_17l | creature | instant/sorcery | other permanent |
|---|--:|--:|--:|--:|--:|
| colours | 0.711 | 0.078 | 0.791 | 0.769 | 0.712 |
| small | 0.857 | 0.163 | 0.854 | 0.775 | 0.739 |
| big | 0.871 | 0.140 | 0.871 | 0.788 | 0.801 |
| frozen:a1 | 0.813 | 0.084 | 0.828 | 0.694 | 0.651 |
| mlp:a1 | 0.787 | 0.106 | 0.830 | 0.634 | 0.491 |
| frozen:a2 | 0.775 | 0.125 | 0.740 | 0.670 | 0.670 |
| mlp:a2 | 0.713 | 0.100 | 0.708 | 0.654 | 0.413 |
| ft:a1 | 0.828 | 0.060 | 0.859 | 0.708 | 0.581 |
| ft0:a1 | 0.811 | 0.126 | 0.744 | 0.703 | 0.803 |
| ft:a2 | 0.828 | 0.082 | 0.840 | 0.685 | 0.708 |
| ft0:a2 | 0.832 | 0.064 | 0.791 | 0.732 | 0.847 |

## fdn-decolour (colour removed from the target)
| arm | rho_sp | rho_17l |
|---|--:|--:|
| colours | -0.301 | -0.036 |
| small | 0.599 | 0.180 |
| big | 0.678 | 0.111 |
| frozen:a1 | 0.645 | 0.006 |
| mlp:a1 | 0.603 | -0.024 |
| frozen:a2 | 0.558 | 0.061 |
| mlp:a2 | 0.456 | 0.048 |
| ft:a1 | 0.614 | -0.037 |
| ft0:a1 | 0.586 | 0.065 |
| ft:a2 | 0.639 | 0.047 |
| ft0:a2 | 0.635 | 0.015 |

## l17 (17Lands GIH, 5 folds of whole sets over 37 sets; curiosity only)
| arm | mean rho | mean rho new cards | creature | instant/sorcery | land | other permanent |
|---|--:|--:|--:|--:|--:|--:|
| colours | 0.183 | 0.188 | 0.192 | 0.062 | 0.027 | 0.220 |
| small | 0.363 | 0.367 | 0.364 | 0.310 | -0.011 | 0.363 |
| big | 0.435 | 0.434 | 0.433 | 0.393 | 0.194 | 0.476 |
| frozen:a1 | 0.361 | 0.357 | 0.369 | 0.241 | 0.085 | 0.422 |
| mlp:a1 | 0.364 | 0.349 | 0.332 | 0.363 | 0.157 | 0.413 |
| frozen:a2 | 0.362 | 0.361 | 0.362 | 0.271 | 0.076 | 0.396 |
| mlp:a2 | 0.380 | 0.370 | 0.361 | 0.378 | 0.053 | 0.392 |
| ft:a2 | 0.450 | 0.447 | 0.434 | 0.415 | 0.110 | 0.476 |
| ft0:a2 | 0.362 | 0.363 | 0.370 | 0.227 | 0.066 | 0.410 |
| ft:a1 | 0.402 | 0.394 | 0.402 | 0.346 | 0.089 | 0.452 |
| ft0:a1 | 0.363 | 0.360 | 0.389 | 0.171 | 0.087 | 0.419 |

## l17-decolour
| arm | mean rho | mean rho new cards |
|---|--:|--:|
| colours | nan (constant target) | nan |
| small | 0.327 | 0.329 |
| big | 0.412 | 0.408 |
| frozen:a1 | 0.313 | 0.307 |
| mlp:a1 | 0.332 | 0.314 |
| frozen:a2 | 0.305 | 0.300 |
| mlp:a2 | 0.327 | 0.316 |
| ft:a2 | 0.410 | 0.402 |
| ft0:a2 | 0.300 | 0.302 |

a2 pretraining log (last epoch, `b1/a2/log.jsonl`): epoch 15 mlm 0.638, mv 1.494, mv_acc 0.388.
