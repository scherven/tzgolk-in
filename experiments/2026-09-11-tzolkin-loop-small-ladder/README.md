---
id: 2026-09-11-tzolkin-loop-small-ladder
title: Tzolk'in self-play ladder, small net (gen0023-gen0025) under the train_forever supervisor
area: tzolkin
kind: run
status: done
started: 2026-09-11 16:03
ended: 2026-09-14 17:51
machine: mac
asked_by: user
recorded: reconstructed (rs/data.nosync/loop + races logs, LADDER.jsonl, session transcript 7b34400e, commits f268dfc/744d2ef/6242a94)
related: [2026-09-10-infra-icloud-replay-loss, 2026-09-14-tzolkin-loop-main-ladder, 2026-09-09-tzolkin-ladder-final]
---

## Question
Does repeated AlphaZero-style self-play (self-play with the newest net → train →
race) keep making the small (width-384) Tzolk'in net stronger, and where does it
plateau? The user was leaving the Mac for a week and asked (2026-09-11) for
"something that continuously runs for that whole time, can repair itself if
something goes wrong … continuously training until it hits the point where it
doesn't get better", with visible progress and proof of the hardening. The plateau
point decided when to move to a bigger net.

## Setup
- Code: `rs/tools/ladder.py` (one generation per call; f268dfc, 744d2ef on 2026-09-10)
  and `rs/tools/train_forever.py` (supervisor written 2026-09-11, run uncommitted,
  committed in 6242a94 on 2026-09-23). Self-play binary built at 744d2ef plus the
  uncommitted fail-fast fix (see 2026-09-10-infra-icloud-replay-loss).
- Command (user launched it): `cd rs && caffeinate -ims nohup python3.12 tools/train_forever.py > data/loop/console.log 2>&1 &`.
  Each generation the supervisor ran
  `tools/ladder.py --games 8000 --steps 4000 --blocks-fast 100 --blocks-deep 40 --concurrency 32 --selfplay-concurrency 24`.
- Per generation: 8,000 self-play games with `mcts:2048:<newest>@0.5:cp=0.06,pri=eval`
  (leaf = ½ net + ½ hand-written `eval::heuristic`), ~760k records; train 4,000 steps,
  lr 0.002, batch 1024×4 perspectives, CPU, warm start from the previous net, 2 %
  held out; export to safetensors; four races with the pinned arena binary
  (`data.nosync/races/bin/arena`, hash db3a4734…):
  `prev` (vs predecessor, 2048 sims, 100 blocks), `anchor` (vs fixed net p2000,
  2048, 100 blocks), `champ` (8192 sims vs the pre-network champion
  `mcts:8192:heuristic:deeper`, 40 blocks), `greedy` (8192 vs `heuristic:full`,
  40 blocks). A block = one seed played with the candidate in each of 4 seats;
  numbers are mean centred score (points vs table mean) ± 95 % CI over blocks.
- Starting net gen0022 (built 2026-09-10 by the first ladder run: +2.71 ± 0.67 vs
  p2000 over 100 blocks; that work belongs to the first-network records).
- Supervisor hardening was tested on fixtures before launch (stage parsing, plateau
  stop, replay pruning, corrupt-net rollback): `code/train_forever_fixture_tests.txt`
  (verbatim commands and outputs from the transcript). Before launch the user also
  asked to "remove all the old, unnecessary data"; ~12 GB of old replay/build dirs
  were deleted (list in Sources).
- Scale/cost: ~15 h self-play + ~7 min train + 4–6 h races per generation; three
  generations in 74 h.

## Decision rule
Set in `train_forever.py` before launch (ladder.py's stopping rule): stop as
"converged" when two consecutive freshly built generations fail to clearly beat
their predecessor in the `prev` race at full blocks (CI lower bound ≤ 0 at 100
blocks). Agreed with the user beforehand: if the small net plateaus, swap to the
MAIN-size net rather than change approach.

## Results
From `results/LADDER.jsonl` (race files copied to `results/`):

| gen | published | vs prev (100 bl) | vs p2000 anchor | vs old champion (40 bl, 8192) | vs heuristic:full (40 bl, 8192) | mean score of the self-play it trained on |
|---|---|---|---|---|---|---|
| gen0022 (start) | 09-10 11:46 | +2.71 ± 0.67 | +2.71 ± 0.67 | – | – | – |
| gen0023 | 09-12 12:32 | **+0.95 ± 0.57** | +4.47 ± 0.70 | +18.22 ± 1.00 | +26.88 ± 1.25 | +52.7 |
| gen0024 | 09-13 22:35 | +0.48 ± 0.67 | +4.92 ± 0.65 | +18.30 ± 1.00 | +26.74 ± 1.10 | +54.7 |
| gen0025 | 09-14 17:51 | −0.21 ± 0.61 | +5.19 ± 0.67 (96 bl) | not run | not run | +55.4 |

- Wall time per generation (supervisor.log): 1,229 / 2,044 / 1,156 min. Self-play
  0.15 games/s at 24 games in flight (mean eval batch ~20, below the GEMM's 32).
- Final held-out training loss: 3.659 / 3.603 / 3.571 (different held-out sets per
  generation, so only roughly comparable).
- 0 failures, 0 self-repairs. gen0025's anchor race stopped at 96/100 blocks and its
  champ/greedy races were never run, because the user stopped the small loop
  (SIGTERM 17:51) once the plateau was clear: "Kill it, we don't need those numbers."
- Interim numbers quoted in chat while races were still running (gen0023 greedy
  +27.15, gen0024 champ +18.17) differ slightly from the final ledger above; use
  the ledger.

## Verdict
The small net plateaued at gen0024–gen0025: vs-prev went +2.71 → +0.95 → +0.48 →
−0.21, so gen0024 and gen0025 both failed to clearly beat their predecessor and
the stopping rule was met (the user stopped the loop minutes before the supervisor
would have). Strength against fixed references was still creeping up (anchor +4.47
→ +5.19), which was read as a capacity/data ceiling of this recipe rather than of
the method. Mean self-play scores rose 52.7 → 55.4 (gen0022 → gen0024 as players). The supervisor ran 74 h with no
failures.

## Next
- Led directly to the MAIN-size swap: 2026-09-14-tzolkin-loop-main-ladder (MAIN
  retrains from scratch on gen0025's self-play; gen0025's weights are not reused).
- `train_forever.py` (retries with backoff, corrupt-net quarantine, replay
  verification, pruning, disk floor, atomic status in `data/loop/status.json`,
  plateau stop) became the standard unattended runner for Tzolk'in.
- Don't run more small-net generations without a new reason (a different target,
  more sims, more games): the recipe was flat for two generations.

## Sources
- `rs/data.nosync/loop/supervisor.log`, `console.log`, `gen-0023.log`, `gen-0024.log`, `gen-0025.log` (self-play summary and HELD lines), `rs/data.nosync/races/LADDER.jsonl` and `gen002{3,4,5}-*.jsonl`. Certain.
- Session transcript `7b34400e-…jsonl`, 2026-09-11 19:18 UTC (the user's request), 19:23–19:53 (supervisor build, fixture tests, data cleanup: removed `data/replay/` 10 GB, `replay-champ/` 906 MB, `replay-gen21/` 208 MB, `trackshape/target*` 543 MB, `data/ckpt/` 28 MB), 2026-09-12/14 status answers, 2026-09-14 21:47 (the user's stop). Certain.
- Commits f268dfc, 744d2ef (ladder.py), 6242a94 (train_forever.py, committed after the run). Certain.
