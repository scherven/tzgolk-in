---
id: 2026-12-22-sims-32-64-identical
title: Why sims-64 search matched sims-32 exactly in the phase0 ladder
area: mtg
kind: probe
status: done
started: 2026-12-22
ended: 2026-12-22 01:15
machine: mac
asked_by: user
recorded: live
related: [2026-12-21-mtg-next-bridge-phase0, 2026-12-21-mtg-search-play-crn]
---

## Question
In the phase0 sims ladder, `search:c08@sims=64,k=4,end=1,same=1,cs=0.3` vs `net:c08` gave win 0.580, margin +0.32, the same as the bridge final's sims=32 arena (`bridge/final/search.json`) to every digit. User: "it suggests a bug somewhere". Does sims=64 play exactly like sims=32 (a budget that collapses, a parser that drops a key), or is the tie a coincidence?


## Setup
- Code reading: `selfplay/src/search.rs` (SearchCfg::parse, sequential halving), `selfplay/src/cli.rs` (`search:` spec, arena), `selfplay/src/runner.rs` (where search is called).
- Runs (`code/run.sh`): the pinned `heur-lab/bin/mtg-play7`, same spec as the ladder, seed 9300 (the ladder's and the bridge final's, so the same first deals), 3 deals = 6 games per setting, `--threads 2`, `nice -n 15`, `--results` and `--log` (actions). Settings: sims 32, 32 again (determinism), 64, 128. Card data: `data.nosync/lab/phase-data-1216` (mtg-play7 cannot read phase's card data after the 12-21 22:14 merge). No compiling.
- Diff (`code/difflogs.py`): per (deal, seat) action sequences, first divergence, scores.
- Output: `/private/tmp/claude-501/s/619014157578/simscheck2/`.


## Decision rule
Set before running. If 32 and 32-again are identical (deterministic) and 32 vs 64 games are identical action for action, sims is not taking effect: find where the budgets collapse (bug). If 32 vs 64 games diverge, sims does take effect and the ladder's equal numbers are a coincidence of a small, correlated sample (note: margin = 4·win − 2 when every game is won or lost, so only one number tied, not two). If 32 vs 32-again already differ, the runs aren't reproducible and per-game diffs say nothing; then fall back to the code reading.


## Results
Runs (3 deals, 6 games each, seed 9300, 2 threads; `results/`, diffs in `results/diff.txt`):

| run | search wins (of 6) | vs s32, games identical action for action |
|---|---|---|
| s32 | 5 | - |
| s32b (repeat) | 5 | **6/6** (deterministic) |
| s64 | 4 | **0/6**, first divergence at action 3–11 |
| s128 | 4 | 1/6 (0/6 vs s64) |

- sims takes effect: 64 and 128 depart from 32 within the first few decisions of nearly every game, and one game's outcome flips between 32 and 64.
- Small-sample ties are common: s64 and s128 also tied here (4/6), with no game the same.
- Code reading (`selfplay/src/search.rs`; mtg-play7 was built from about 75ef633, with the same halving loop): `per = (sims / (phases * cands)).max(1)` at search.rs:273. With k = 4 (phases = 2): phase 1 gives 2/4/8/16 playouts per candidate for sims 16/32/64/128, phase 2 gives 4/8/16/32. With 3 candidates: 2/5/10/21. Nothing clamps them, and the parser (search.rs:113–137) errors on unknown keys rather than ignoring them. `same=1` draws `per` new worlds per phase, each with its own determinize seed (`imagined`/`determinize`), so extra sims are extra worlds.
- Why the ladder numbers matched to every digit: MTG scores are ±1 per game (`score_scale` 1.0), so per game margin = ±2 and per deal margin = 4·win − 2. Margin, margin CI and win CI are all functions of the win count. Only one number tied: 116/200 wins. For two independent Binomial(200, 0.58) the chance of an exact tie is about 1/√(4π·48.7) ≈ 4%; on shared deals it is somewhat higher. Unlucky, not a bug.
- Side findings (real, but not this cause):
  1. `phases` is set from the largest candidate count in the whole batch (search.rs:266). A root with 2 legal moves in a batch with a ≥3-candidate root gets 2 phases: phase 1 gives each candidate sims/4, halving leaves 1, and phase 2 is skipped. It spends only half its budget, and how much it spends depends on its batch-mates.
  2. Roots with a single legal move are still searched (runner.rs:392 partitions on decision kind only, with no `legal.len() > 1` filter), spending sims/phases playouts on a forced move. That wastes compute only.
  3. An older check (`simscheck/r32.jsonl`, 12-21 20:45) disagrees with s32 here on 2 of its games. It probably differs in card data or thread count (mtg-play7 predates ddbf39b's per-root streams, so runs may depend on threads). Not pursued.


## Verdict
**No bug: the 32 = 64 tie is a coincidence.** sims changes play from the first few decisions (0/6 identical games, 32 vs 64), and repeat runs are bit-identical. The ladder's identical margin and CIs follow from the identical win count (margin = 4·win − 2 with ±1 scores). So the sims-64 number is a real, separate measurement: on 200 games, 64 sims ≈ 32 sims (0.580 each, ±0.05), i.e. flat after 32. That fits "expect one or two rounds of gain" in the phase0 rule, within the wide CIs. The CRN +9 result (2026-12-21-mtg-search-play-crn) and the ahead=4 arena use the same code and are not affected by this. Both are upper bounds for a different reason: open decklists before 7b57aa5.


## Next
- Mark the phase0 sims ladder resolved: 64 is a valid point.
- Optional fixes (unapplied): compute `phases` per root from `r.cands.len()` instead of the batch max (search.rs:266), and skip searching roots with one legal move. Both need a rebuild; the first changes search's budget for 2-move roots, so re-measure after.
- A sims ladder that can tell 32 from 64 needs far more than 200 games (or paired per-game results with `--results`). Use mtg-play13 with `MTG_GUESS_DECKS=300` for fair numbers.


## Sources
- `mtg/data.nosync/bridge/phase0/sims-{16,64}.json`, `bridge/final/search.json` (the ladder numbers); `mtg/tools/phase0.py`, `bridge_final.py` (seed 9300 in both).
- This record's `results/` (arena json/jsonl, game logs, diff.txt) and `code/` (run.sh, difflogs.py, gate.sh: pauses the arena while the night job times).
- Output folder `/private/tmp/claude-501/s/619014157578/simscheck2/`.

