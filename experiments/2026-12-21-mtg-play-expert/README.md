---
id: 2026-12-21-mtg-play-expert
title: Expert iteration for FDN play - train the net toward 32-sim search (play-expert)
area: mtg
kind: run
status: running
started: 2026-12-21 13:46
ended:
machine: pc
asked_by: user
recorded: reconstructed (run mirror, BRIDGE_FINAL_REPORT.md, transcript); status as of 2026-12-21 20:55
related: [2026-12-21-mtg-bridge-final-eval, 2026-12-21-mtg-next-bridge-phase0, 2026-12-18-mtg-bridge-run]
---

## Question
Can the play net absorb its own search? 32-sim CRN search over the final bridge net (c08) beats the net by ~8 points; play PPO had stopped improving. The user asked about "way deeper search" (12-20 23:34) and then: "yeah set that up on the pc. i want the analysis before we start more training" (08:29).

## Setup
- Code: `selfplay/train/expert.py` (MTG support 794f361; settings file 0b693fc; training-volume fix cbd8a14), PC release `mtg-play`.
- trainctl job `play-expert` on the PC (`results/run-config.json`; settings `results/expert.json`): init `bridge-play/state.pt` (~i1966); each round 1,000 self-play games, 10% of decisions searched (`sims=32,k=4,end=1,same=1,cs=0.3`); cross-entropy to search's move on confident rows (≥ 0.9), KL to an anchor elsewhere; vcoef 0.5; eval each round vs c08 (`bridge-play/nets/i01960`), 400 deals; decks = final drafter's; 24-hour limit (to 12-22 13:46).
- Rounds 0–5: 3 epochs, minibatch 4096, lr 1e-4, KL to the round's start net (~3 s of training per ~40 min round).
- From 17:44 (round 6 on; user: "fix play-expert to train more per round now", 17:39): `--window 4` (last 4 rounds of games), 4 epochs, minibatch 1024, `--anchor init` (KL to the starting net).

## Decision rule
Proposed in `BRIDGE_FINAL_REPORT.md` and kept: stop if after 10 rounds the net is not ahead of c08 by more than its interval (later stated as "by round 10–12"); stop if parity > 1e-3 or entropy > 0.6.

## Results
So far (`results/log.jsonl`, `results/eval/`), win vs c08 (800 games, ±~0.021):

| round | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| win | 0.513 | 0.495 | 0.496 | 0.485 | 0.507 | 0.501 | 0.515 | 0.496 | 0.504 | 0.501 | 0.518 |

Search departs from the net on 16% → 18% of searched decisions; entropy 0.34 → 0.38; value EV 0.27–0.34; parity ≤ 3e-4; train rows 83k → 326k after the fix.

## Verdict
Unfinished. No gain through round 10: round 10 (0.518 ± 0.021) is not ahead of c08 beyond its interval, so the stopping rule's 10-round condition is met, but the run was still collecting round 11 at 20:54. Whether to stop at 10 or allow to 12 (rounds since the 17:44 fix) is the open decision. Entropy and parity are within limits.

## Next
If it stays flat: play stays on PPO plus search at play time only (`NEXT_BRIDGE_IDEAS.md`). Ideas not yet tried: value targets from search, more sims, searching attack/block decisions (search currently covers priority decisions only).

## Sources
- Mirror `mtg/data.nosync/runs/play-expert/` (config, expert.json, log.jsonl, eval/, status.json).
- `mtg/BRIDGE_FINAL_REPORT.md` ("The expert-iteration run"), `mtg/NEXT_BRIDGE_IDEAS.md` §1.
- Transcript `4a81ad7f-…jsonl`: user 12-20 23:34, 12-21 08:29 and 17:39; assistant 13:50, 17:25, 17:42, 17:46 local.
- Confidence: high for numbers; the mirror may lag the PC.
