# Probe values (ppo4-final)

Each value is the probed seat's final margin in that arm minus the baseline arm's, in the same game from the same point with the same dice and draws afterwards. Negative = worse than the net's own choice.

## Value of each action vs the net's own choice (points)

40000 probes. a turn's action, forced; the net plays within it

| arm | round 1 | round 2 | round 3 | round 4 | all |
|---|---|---|---|---|---|
| cards | -0.79 ± 0.20 | -1.01 ± 0.16 | -2.09 ± 0.13 | -3.99 ± 0.10 | -1.75 ± 0.09 |
| eggs | -2.00 ± 0.22 | -0.93 ± 0.16 | -0.44 ± 0.11 | -0.38 ± 0.06 | -1.05 ± 0.09 |
| food | -1.42 ± 0.24 | -1.67 ± 0.18 | -2.14 ± 0.13 | -3.47 ± 0.10 | -2.04 ± 0.10 |
| play | -0.85 ± 0.22 | -0.55 ± 0.16 | -0.62 ± 0.11 | -0.76 ± 0.09 | -0.69 ± 0.08 |

How often the net picks each arm:

| round | cards | eggs | food | play |
|---|---|---|---|---|
| r1 | 0.35 | 0.20 | 0.11 | 0.34 |
| r2 | 0.24 | 0.25 | 0.13 | 0.37 |
| r3 | 0.11 | 0.41 | 0.08 | 0.39 |
| r4 | 0.04 | 0.59 | 0.04 | 0.33 |

By the length of the row the arm uses (birds already in it):

| arm | 0 birds | 1 birds | 2 birds | 3 birds | 4 birds | 5 birds |
|---|---|---|---|---|---|---|
| cards | -1.67 ± 0.33 | -1.22 ± 0.18 | -1.50 ± 0.11 | -3.21 ± 0.15 | -3.41 ± 0.27 | -5.03 ± 0.63 |
| eggs | -2.38 ± 0.24 | -1.00 ± 0.21 | -0.36 ± 0.16 | -0.31 ± 0.13 | -0.36 ± 0.09 | -0.27 ± 0.11 |
| food | -2.11 ± 0.20 | -1.98 ± 0.15 | -1.75 ± 0.14 | -2.61 ± 0.19 | -3.12 ± 0.38 | -3.46 ± 0.98 |

## Row bonus conversions vs the net's choice

20000 probes. yes = convert (bird for a die, food for an egg, egg for a card)

| arm | round 1 | round 2 | round 3 | round 4 | all |
|---|---|---|---|---|---|
| no | -0.59 ± 0.29 | -0.42 ± 0.22 | -0.36 ± 0.14 | -0.37 ± 0.08 | -0.45 ± 0.11 |
| yes | -0.43 ± 0.18 | -0.35 ± 0.14 | -0.33 ± 0.12 | -0.13 ± 0.06 | -0.33 ± 0.07 |

How often the net picks each arm:

| round | no | yes |
|---|---|---|
| r1 | 0.29 | 0.71 |
| r2 | 0.32 | 0.68 |
| r3 | 0.49 | 0.51 |
| r4 | 0.28 | 0.72 |

| conversion | value |
|---|---|
| card_bonus no | -0.69 ± 0.29 |
| card_bonus yes | -0.00 ± 0.00 |
| egg_bonus no | -0.15 ± 0.06 |
| egg_bonus yes | -0.59 ± 0.14 |
| food_bonus no | -0.74 ± 0.26 |
| food_bonus yes | -0.26 ± 0.16 |

## Optional brown powers vs the net's choice

10000 probes. 

| arm | round 1 | round 2 | round 3 | round 4 | all |
|---|---|---|---|---|---|
| no | -1.47 ± 0.67 | -0.78 ± 0.38 | -0.66 ± 0.21 | -0.63 ± 0.09 | -0.79 ± 0.15 |
| yes | +0.07 ± 0.22 | -0.05 ± 0.09 | +0.03 ± 0.06 | -0.06 ± 0.03 | -0.01 ± 0.04 |

How often the net picks each arm:

| round | no | yes |
|---|---|---|
| r1 | 0.08 | 0.92 |
| r2 | 0.05 | 0.95 |
| r3 | 0.06 | 0.94 |
| r4 | 0.16 | 0.84 |

## Die picks in the gain-food action vs the net's choice

19912 probes. reset = reroll the feeder (when allowed)

| arm | round 1 | round 2 | round 3 | round 4 | all |
|---|---|---|---|---|---|
| die | -0.06 ± 0.13 | -0.21 ± 0.10 | +0.00 ± 0.09 | +0.01 ± 0.07 | -0.10 ± 0.06 |
| reset | -0.12 ± 0.27 | +0.08 ± 0.13 | -0.11 ± 0.14 | -0.09 ± 0.13 | -0.02 ± 0.09 |
| stop | -4.02 ± 0.35 | -3.28 ± 0.22 | -2.41 ± 0.19 | -2.27 ± 0.19 | -3.17 ± 0.14 |

How often the net picks each arm:

| round | die | reset | stop |
|---|---|---|---|
| r1 | 0.85 | 0.15 | 0.00 |
| r2 | 0.75 | 0.25 | 0.00 |
| r3 | 0.78 | 0.22 | 0.00 |
| r4 | 0.78 | 0.22 | 0.00 |

## Card picks in the draw-cards action vs the net's choice

20000 probes. deck = blind draw, tray = best tray card by the net, stop = end the action early

| arm | round 1 | round 2 | round 3 | round 4 | all |
|---|---|---|---|---|---|
| deck | -0.48 ± 0.12 | -0.01 ± 0.11 | -0.06 ± 0.13 | -0.05 ± 0.15 | -0.23 ± 0.07 |
| stop | -3.57 ± 0.30 | -3.02 ± 0.25 | -2.60 ± 0.25 | -2.17 ± 0.32 | -3.17 ± 0.16 |
| tray | -0.75 ± 0.26 | -0.66 ± 0.22 | -0.28 ± 0.20 | -0.17 ± 0.22 | -0.62 ± 0.15 |

How often the net picks each arm:

| round | deck | stop | tray |
|---|---|---|---|
| r1 | 0.86 | 0.00 | 0.14 |
| r2 | 0.82 | 0.00 | 0.18 |
| r3 | 0.71 | 0.00 | 0.29 |
| r4 | 0.66 | 0.00 | 0.34 |

## Exchange rates: one more resource at the start of a turn (points)

40000 probes. vs no gift

| arm | round 1 | round 2 | round 3 | round 4 | all |
|---|---|---|---|---|---|
| card | +2.63 ± 0.25 | +1.71 ± 0.19 | +1.18 ± 0.14 | +0.61 ± 0.08 | +1.67 ± 0.10 |
| egg | +1.70 ± 0.25 | +1.13 ± 0.16 | +0.76 ± 0.10 | +0.69 ± 0.05 | +1.10 ± 0.08 |
| fish | +2.68 ± 0.23 | +1.70 ± 0.17 | +1.15 ± 0.12 | +0.84 ± 0.07 | +1.71 ± 0.09 |
| fruit | +2.75 ± 0.23 | +1.94 ± 0.17 | +1.12 ± 0.12 | +0.78 ± 0.07 | +1.79 ± 0.09 |
| invertebrate | +3.39 ± 0.23 | +2.13 ± 0.17 | +1.31 ± 0.12 | +0.87 ± 0.07 | +2.10 ± 0.09 |
| rodent | +2.70 ± 0.23 | +1.93 ± 0.17 | +1.24 ± 0.12 | +0.77 ± 0.07 | +1.79 ± 0.09 |
| seed | +2.91 ± 0.23 | +1.92 ± 0.17 | +1.30 ± 0.13 | +0.84 ± 0.07 | +1.88 ± 0.09 |

## Where to play a bird vs the net's own choice (points)

30000 probes. birds with two or more legal habitats

| arm | round 1 | round 2 | round 3 | round 4 | all |
|---|---|---|---|---|---|
| forest | -4.09 ± 0.30 | -3.48 ± 0.21 | -2.22 ± 0.16 | -0.65 ± 0.10 | -3.01 ± 0.12 |
| grassland | -1.64 ± 0.22 | -0.13 ± 0.09 | -0.14 ± 0.06 | -0.24 ± 0.08 | -0.66 ± 0.08 |
| wetland | -2.89 ± 0.24 | -4.64 ± 0.24 | -3.81 ± 0.19 | -1.11 ± 0.15 | -3.49 ± 0.12 |

How often the net picks each arm:

| round | forest | grassland | wetland |
|---|---|---|---|
| r1 | 0.14 | 0.42 | 0.43 |
| r2 | 0.13 | 0.80 | 0.07 |
| r3 | 0.15 | 0.81 | 0.03 |
| r4 | 0.41 | 0.50 | 0.09 |

By the length of the row the arm uses (birds already in it):

| arm | 0 birds | 1 birds | 2 birds | 3 birds | 4 birds | 5 birds |
|---|---|---|---|---|---|---|
| forest | -3.73 ± 0.23 | -2.74 ± 0.18 | -2.03 ± 0.20 | -1.66 ± 0.29 | -1.32 ± 0.62 |  |
| grassland | -1.58 ± 0.21 | -0.20 ± 0.12 | -0.06 ± 0.09 | -0.06 ± 0.07 | -0.56 ± 0.14 |  |
| wetland | -3.36 ± 0.31 | -2.57 ± 0.22 | -4.38 ± 0.20 | -3.22 ± 0.28 | -3.32 ± 0.67 |  |

