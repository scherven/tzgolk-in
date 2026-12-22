---
id: 2026-12-21-mtg-search-play-crn
title: Search on the play net with common random numbers (same worlds), 16 vs 32 sims, to end of game
area: mtg
kind: arena
status: done
started: 2026-12-21 01:55
ended: 2026-12-21 05:36
machine: mac
asked_by: user
recorded: reconstructed (run folders search-play3..6, PLAY_NOTHING_REPORT.md, transcript 4a81ad7f; see Sources)
related: [2026-12-20-mtg-search-play-horizon, 2026-12-21-mtg-phase-ai-net-vs-phase]
---

## Question
In 2026-12-20-mtg-search-play-horizon, search was neutral, most likely because each candidate was judged on different random worlds. If every candidate is played out in the same sampled worlds (`same=1`), with a smaller c_scale and more sims, does search on the net beat the net alone on the same deals? Is there a dose response? A clear gain would make it the expert-iteration teacher.

## Setup
- Code: selfplay Gumbel search, options `same=1` and `cs=0.3` (afe7876, 5d1239b). Fair MTG determinize: cfc7a5d.
- Binary `heur-lab/bin/mtg-play7`, the same env as the horizon record, 6 threads.
- Search spec: `search:c01@sims={16,32},k=4,end=1,same=1,cs=0.3`.

| Job | Step | Opponent | Deals | Seed |
|---|---|---|---|---|
| search-play3 | crn32-vs-c00 | net c00 | 100 | 22 |
| search-play4 | crn32-vs-c00-s23 | net c00 | 100 | 23 |
| search-play4 | net-vs-c00-s23 (control) | net c00 | 100 | 23 |
| search-play5 | crn16-vs-c00 | net c00 | 100 | 22 |
| search-play6 | crn32-vs-heur | heuristic | 100 | 21 |

- The seed-22 net control is `search-play2/net-vs-c00-log`. Steps are in `code/`, logs in `results/`.
- Cost: crn32 took 4,800–5,200 s per 200 games.
- Phase-AI arm: none (mtg-play arena can't seat phase); see 2026-12-21-mtg-phase-ai-net-vs-phase.

## Decision rule
None written. Implicitly: search beats the net alone on the same deals beyond the CI.

## Results
200 games per row.

| Arm | vs | Search win | Net alone, same deals |
|---|---|---|---|
| sims16, independent worlds | c00, seed 22 | 0.555 ±0.061 | 0.545 ±0.048 |
| sims16, same worlds, cs 0.3 | c00, seed 22 | 0.580 ±0.055 | 0.545 ±0.048 |
| **sims32, same worlds, cs 0.3** | c00, seed 22 | **0.625** ±0.053 | 0.545 ±0.048 |
| sims32, same worlds | c00, seed 23 | **0.710** ±0.054 | 0.608 ±0.059 |
| sims32, same worlds | heuristic, seed 21 | **0.850** ±0.045 | 0.791 ±0.034 (400 games) |

- Pooled vs c00 (400 games each): search 0.668, net 0.576, about **+9 points**.
- Search still never held flash creatures for the opponent's turn.

## Verdict
- Search on the net works once noise is controlled, with a clear dose response on the same deals: 0.545 → 0.555 → 0.580 → 0.625.
- Per-seed gains overlap within their CIs. The pooled +9 is the robust number.
- At about 25–60 s per game, it's a training signal, not a way to play.
- **Caveat found 2026-12-21 22:00:** the searching side knew the opponent's exact 40 cards. Its imagined worlds deal the opponent's hidden cards
  from their real decklist (phase's `determinize_opponents`), which nobody has shown in a draft game. So these gains are what search is worth with
  open decklists, an upper bound for a real game. Measured fairly in 2026-12-21-mtg-search-ahead (arm `a4guess`). The imagined worlds also kept
  the real game's random stream; that changed nothing here, because the only 4 Foundations cards that use randomness order the bottom of a library.

## Next
- Recommended expert iteration with `sims=32,k=4,end=1,same=1,cs=0.3`, `frac≈0.1`, on the PC. This became the play-expert run (another agent's record).
- `mtg/NEXT_BRIDGE_IDEAS.md` proposes a sims ladder.
- Don't use short "turns" horizons for MTG.

## Sources
- `mtg/PLAY_NOTHING_REPORT.md` (6d09f08, 46fd7e4).
- `mtg/data.nosync/search-play{3,4,5,6}/*.log`; `runs/search-play{3..6}/log.jsonl`.
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`, 2026-12-21 06:54–09:48 UTC.
- High confidence.
