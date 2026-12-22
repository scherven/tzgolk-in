---
id: 2026-12-19-mtg-text-fit-17l
title: Card text fitted to 17Lands GIH with each set held out (4 sets, then all 37 sets after fetching every 17Lands set)
area: mtg
kind: probe
status: done
started: 2026-12-19 08:55
ended: 2026-12-19 10:09
machine: mac
asked_by: user
recorded: reconstructed (heur-lab fit17l outputs, run l17-fetch, commits, session 4a81ad7f; see Sources)
related: [2026-12-19-mtg-mana-regression-vs-17l, 2026-12-19-mtg-card2vec-a1, 2026-12-19-mtg-heur-dsk-ktk-loso]
---

## Question
How well can card text predict human card quality on a set it has never seen, when fitted to strong-player targets? User: "I know this is
cheating by my previous metric but for my curiosity can we try fitting them to 17lands data? Hold each set out, one at a time, and see
where the prediction holds and where it fails… regress on more than just creatures" (2026-12-19 08:55 local), then "Download every set
and try it" (08:59). Tells us whether text features or too few sets are the limit (and sets the bar for card2vec).

## Setup
- Code: `mtg/tools/text_fit17l.py` (commit `dc66fa8`; `--sets all`, inner CV by groups of sets in `a1d494e`); features from phase's parsed
  text via `text_value.py`: small (rules2 parts + numeric facts, ~30) and big (small + structural token bag, ~500), optional printed
  rarity (from the user's mtg-analyzer Scryfall dump). Target: GIH WR z-scored within set. Ridge lambda chosen inside training sets.
- Fetch: `mtg/tools/l17_fetch.py` (commit `68cbe38`) as trainctl job `l17-fetch` (`code/l17-steps.json`), 09:00–10:02: 17Lands' index
  (`/api/public_datasets`, new host data.17landscapes.com after old links returned 403) → 37 sets reduced to
  `mtg/data.nosync/human/SET-gih.json`, raw files deleted except FDN/DSK/KTK/KHM. Disk was cleared first (14 → 340 GB free).
- Runs: 4-set (FDN/DSK/KTK/KHM, 3 train → 1 test) → `heur-lab/fit17l.json`, `fit17l-rarity.json`; 37-set → `fit17l-all.json/.log`.
  All copied to `results/`. Inline commands: `code/transcript-commands.txt`.
- Baselines: rules2 (hand rules), rarity alone, human pick order ATA (the human bar).

## Decision rule
none set (curiosity check, never used by agents).

## Results
4 sets, held-out rho (text + rarity / rules2 / rarity alone): FDN 0.39/0.35/0.16, DSK 0.28/0.23/0.25, KTK 0.44/0.35/0.26,
KHM 0.40/0.27/0.21. In-sample on all four: 0.65–0.79.

37 sets (each held out, trained on 36), from `fit17l-all.json`:

| Model | median | mean | range |
|---|---|---|---|
| rules2 (hand rules) | 0.31 | — | 0.12–0.45 |
| small fit | 0.39 | 0.393 | 0.22–0.58 |
| big fit (text + rarity) | **0.46** | 0.459 | 0.25–0.58 |
| human pick order (ATA) | 0.65 | — | 0.48–0.77 |

- 3 → 36 training sets lifted FDN 0.39→0.56, DSK 0.28→0.41, KTK 0.44→0.53, KHM 0.40→0.46.
- Best SNC/VOW/AFR/BRO/FDN (0.56–0.58); worst Powered Cube 0.25, HOB/FRA/SOS 0.34–0.35. Instants/sorceries and lands weakest; context
  cards (counterspells, draw, planeswalkers, Rooms) underrated; synergy cards overrated.
- Chosen lambda sat at the edge of the grid (more regularisation might help; card2vec's later probe widened it).

## Verdict
The limit was too few sets, not missing features: with 36 sets, a token-bag text model reaches ~0.46, two-thirds of the human pick-order
bar, comparable to our best self-play card values on FDN/KTK (0.53/0.61). This "big" bag became the baseline every encoder had to beat.

## Next
- [2026-12-19-mtg-card2vec-research](../2026-12-19-mtg-card2vec-research/README.md) → card2vec a1/b1 (neither beat the bag clearly).
- Many-set self-play targets proposed (clean version of this test); not run.
- 17Lands-fitted models must never feed an agent.

## Sources
- Certain: `mtg/data.nosync/heur-lab/fit17l*.json|.log`, `heur-lab/l17/fetch-all.log`, `runs/l17-fetch/*`, commits `dc66fa8`, `68cbe38`,
  `a1d494e`; medians recomputed from `fit17l-all.json`.
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`: user 13:55/13:59 UTC, reports 13:56, 14:18, 15:02, 15:09 UTC on 2026-12-19
  (local = UTC−5). ATA and rules2 ranges and the 3→36 table are quoted from the 15:09 report.
- Confidence: high.
