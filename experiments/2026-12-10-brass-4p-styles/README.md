---
id: 2026-12-10-brass-4p-styles
title: 4p-styles, style slots (Pottery, cotton, links, income) in 30% of games
area: brass
kind: run
status: done
started: 2026-12-10 11:20
ended: 2026-12-11 07:20
machine: mac
asked_by: user
recorded: reconstructed (run folder, habits, LEAGUE.md, transcript d34fba56)
related: [2026-12-10-brass-exploiters, 2026-12-12-brass-styles-sweep, 2026-12-13-brass-cont-long-vs-styles, 2026-12-12-brass-search-on-styles]
---

## Question
Can one net hold several competent styles, and does any style (e.g. Pottery) stay within ~3 VP of the main net while actually playing differently? If so, 4p-b is missing a viable strategy. The user said "Yes, start 1 and 2" (exploiter curve and styles).

## Setup
- Code: `55f54e0` (style slots in `selfplay`: style embedding added to the stem, λ_k shaping with the aux head as baseline, λ shrinks ×0.8 below the floor), `6661cd9` (`brass/ai/campaigns/styles.json`), `de150e2` (`brass/ai/campaigns/styles-4p-b.json`), `faaca9e` (`habits --policy` per slot).
- Settings: init 4p-b i2603, `--style-set styles.json --style-prob 0.3`, λ 0.5 (Pottery, cotton) and 0.3 (links, income), floor −8 VP; otherwise 4p-b's settings. 3,375 iterations in 20 h.
- Per-slot habits on iterations 300–600 (~1,600 seats per slot), commands in `code/session_commands.sh`.

## Decision rule
Stated 14:59 Dec 10: a style within ~3 VP of main while following its plan = a strategy 4p-b is missing; a style that only wins its bonus by losing badly = neglect was probably right.

## Results
- Slot margins vs main (last 50 of first 475 iterations): Pottery −0.09, cotton −0.57, links −0.35, income −0.21; λ never shrank.
- Habits vs main: Pottery VP 8.30 vs 6.85 (+1.5), link VP 58.0 vs 55.9 (+2.0), income 15.3 vs 14.6 (+0.7); cotton unmoved (0.08–0.09 VP); Pottery III+ 0 in every slot.
- Main net at the end (500 deals): alone vs 3 × i2603 +1.70 ± 0.45; i2603 vs 3 × 4p-styles −4.69; vs 3 × 4p-a +3.50 ± 0.53. At i1000 it equalled the plain control (+1.2).
- `results/eval_summary.txt`, `results/4p-styles-p*.jsonl` (habits per slot).

## Verdict
Styles tilt toward their targets at < 0.6 VP cost but none found a different plan; cotton gets no reward signal because nothing builds it. 4p-styles became the strongest net, but later tests showed that was its longer training, not the styles ([2026-12-12-brass-styles-sweep], [2026-12-13-brass-cont-long-vs-styles]). A stronger-bonus run (λ ~2, 60% share) was proposed and not run; the user: "no, let everything finish."

## Next
Style slots became league entries (i2530 slots); search on 4p-styles gave the strongest player ([2026-12-12-brass-search-on-styles]). Drop style slots for Brass unless a new reason appears.

## Sources
`brass/data.nosync/runs/4p-styles`, `brass-styles.log`, `brass/data.nosync/habits/4p-styles-p*.jsonl`; `selfplay/LEAGUE.md`; transcript d34fba56 (15:15Z, 19:53Z, 20:15Z Dec 10; 14:34Z Dec 11). High confidence.
