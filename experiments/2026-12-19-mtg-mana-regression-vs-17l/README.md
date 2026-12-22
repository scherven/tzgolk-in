---
id: 2026-12-19-mtg-mana-regression-vs-17l
title: The user's French-vanilla mana-cost regression, and a whole-text mana-value regression, as card values vs 17Lands
area: mtg
kind: probe
status: done
started: 2026-12-19 08:49
ended: 2026-12-19 08:51
machine: mac
asked_by: user
recorded: reconstructed (session 4a81ad7f transcript, rescued scratch rd_cost.py; see Sources)
related: [2026-12-19-mtg-text-fit-17l, 2026-12-19-mtg-heur-ga-values]
---

## Question
Can a regression of printed mana cost on card features (the user's earlier project) replace hand-tuned text-rule values? User: "i actually did
a regression like this as a project; it was only for french vanilla creatures… Maybe we could use those values or do another kind of
regression to try to get them more accurate rather than hand tuning?" (2026-12-19 08:49 local).

## Setup
- Inputs: the user's notebook `~/Documents/GitHub/mtg-analyzer/mtganalyzer2.ipynb` (1,469 French-vanilla creatures; outputs read, not
  re-fitted); phase `card-data.json`; 17Lands GIH WR per set (`mtg/data.nosync/human/*`), yardstick only.
- Test 1: score creatures by (formula cost − actual cost) using the user's coefficients; compare with rules2 (the hand-written text rules).
- Test 2 (`code/rd_cost.py`, rescued scratch): ridge regression of printed mana value on all structural text features over ~32k cards with
  FDN/DSK/KTK/KHM held out; value = predicted − actual mana value.
- Inline commands: `code/transcript-commands.txt`.

## Decision rule
none set; implied: beat rules2's Spearman rho vs 17Lands on the four sets.

## Results
User's coefficients (mana per unit): power 0.65, toughness 0.50; double strike 1.46, flying 0.79, indestructible 0.77, flash 0.76, first
strike 0.61, deathtouch 0.55, lifelink 0.47, vigilance 0.38, menace 0.36, trample 0.32, defender −0.92; mythic −2.9; −0.03 per year.

Spearman rho vs 17Lands GIH WR:

| Set | user values (creatures) | rules2 (creatures) | rules2 (all cards) | all cards, user creature values |
|---|---|---|---|---|
| FDN | 0.25 | 0.29 | 0.35 | 0.32 |
| DSK | 0.04 | 0.05 | 0.23 | 0.17 |
| KTK | 0.34 | 0.33 | 0.35 | 0.35 |
| KHM | 0.32 | 0.27 | 0.27 | 0.28 |

Test 2: predicts mana value within ~0.85 typically, but "undercosted" agrees with 17Lands at only 0.08–0.30, worse than rules2.

## Verdict
No: mana cost measures what designers charge across all formats, not Limited value (fair removal is still premium; mythics are pushed).
The method is fine, the target is wrong.

## Next
- Led directly to fitting text to a value target: [2026-12-19-mtg-text-fit-17l](../2026-12-19-mtg-text-fit-17l/README.md) (17Lands,
  curiosity) and the proposal of many-set self-play targets.
- Do not use designer cost as a value target again.

## Sources
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`: user 13:49 UTC, commands 13:49–13:51 UTC, report 13:51 UTC on 2026-12-19
  (local = UTC−5). `code/rd_cost.py` from `experiments/recovered/scratch/619014157578/scratchpad/rd_cost.py`.
- Confidence: medium — numbers are from the in-session report; the scoring script for Test 1 was inline and is only in the transcript
  extract if it matched the filter.
