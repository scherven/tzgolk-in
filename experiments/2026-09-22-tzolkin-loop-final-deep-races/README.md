---
id: 2026-09-22-tzolkin-loop-final-deep-races
title: Final 8192-sim races of the converged net genm0004 (vs old champion, vs heuristic:full)
area: tzolkin
kind: arena
status: done
started: 2026-09-22 19:53
ended: 2026-09-22 23:32
machine: mac
asked_by: user
recorded: reconstructed (rs/data.nosync/loop/final-races.log, races/genm0004-{champ,greedy}.jsonl, LaunchAgent plist, session transcript 7b34400e)
related: [2026-09-14-tzolkin-loop-main-ladder, 2026-09-11-tzolkin-loop-small-ladder]
---

## Question
What are the shippable headline numbers of the final net genm0004? The MAIN climb
had skipped the expensive 8192-sim races after genm0001, so only genm0001 had them
(champion +21.60, heuristic:full +30.41). The agent offered to run them once the
campaign converged; the user answered "yes, run that. great!" (2026-09-22).

## Setup
- Code: `rs/tools/final_deep_races.py` (written for this, committed in 6242a94), which
  calls `ladder.py`'s race helpers with the pinned arena (`data.nosync/races/bin/arena`,
  hash db3a4734…) and `--resume`.
- Launch: LaunchAgent `code/com.simon.tzolkin.finalraces.plist`:
  `caffeinate -ims python3.12 rs/tools/final_deep_races.py --net genm0004`, stdout to
  `rs/data.nosync/loop/final-races.log`; RunAtLoad, restart only on failure.
- Races (solo mode: 1 candidate vs 3 baselines, all 4 seats per seed, 40 blocks =
  160 games each):
  - `champ`: `mcts8192/genm0004.safetensors@0.5:pri=eval:cp=0.02` vs the pre-network
    champion `mcts8192/heuristic:pt=1:pmin=2:cp=0.02`; 6,875 s.
  - `greedy`: same candidate vs `heuristic:full`; 6,276 s.

## Decision rule
none set (measurement). The comparison point was genm0001's +21.60 / +30.41.

## Results
`results/final-races.log.stripped.txt`, `results/genm0004-{champ,greedy}.jsonl`:

| race | mean centred score (95 % CI) | points vs baseline | win rate (null 0.25) | cand. score vs baseline | genm0001 | small gen0024 |
|---|---|---|---|---|---|---|
| vs old champion (8192) | **+21.81 (+20.74, +22.87)** | +29.08 | 0.969 | 73.9 vs 44.9 | +21.60 ± 1.26 | +18.30 |
| vs heuristic:full | **+31.48 (+30.20, +32.77)** | +41.98 | 1.000 | 86.5 vs 44.5 | +30.41 ± 1.17 | +26.74 |

n in every interval is 40 blocks (games sharing a seed are correlated). Games ran
the full 27 rounds. The ladder ledger line printed by the script reports the CIs as
± 1.03 and ± 1.25 (the ladder's own CI calculation; the arena's printed intervals
are ±1.07 and ±1.29).

The LaunchAgent stayed loaded and re-ran the script at later logins; every re-run
found both races complete ("40 blocks already on file, skipping") and re-printed the
same numbers, the last on 2026-12-10 09:35. Those re-runs measured nothing new. The
arena binary had changed by then (b862a925…), and the script kept the pinned one.

## Verdict
genm0004 is the strongest Tzolk'in agent measured: +31.5 points a game over
`heuristic:full` (won all 160 games) and +21.8 over the pre-network champion. Over
genm0001 the gain is small and inside the noise on both races (+0.2 and +1.1), which
matches the flat vs-prev results of genm0003/genm0004. Over the small net's last deep
numbers (gen0024) it is +3.5 and +4.7.

## Next
- genm0004 is the reference net for later Tzolk'in work (`tui --explain`, the
  Architecture restart test 2026-12-14-tzolkin-arch-restart-test).
- Don't rerun these races on genm0004: the jsonl files are complete and the script
  skips them. To race another net: `tools/final_deep_races.py --net NAME`.
- The `com.simon.tzolkin.finalraces` LaunchAgent is still loaded and reruns (and
  skips) at every login; `launchctl bootout gui/501/com.simon.tzolkin.finalraces`
  removes it.

## Sources
- `rs/data.nosync/loop/final-races.log` (carriage-return progress lines stripped into `results/`), `rs/data.nosync/races/genm0004-champ.jsonl` (mtime 2026-09-22 21:47), `genm0004-greedy.jsonl` (23:32). Certain.
- `~/Library/LaunchAgents/com.simon.tzolkin.finalraces.plist` (copied to `code/`). Certain.
- Session transcript `7b34400e-…jsonl`, 2026-09-22 23:50–23:53 UTC (offer and the user's yes) and 2026-09-23 15:19 (results). The start time is taken from the launch message (23:53 UTC = 19:53 local). Certain.
- Commit 6242a94 (`final_deep_races.py`). Certain.
