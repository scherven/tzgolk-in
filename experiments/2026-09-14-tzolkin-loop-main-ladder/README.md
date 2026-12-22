---
id: 2026-09-14-tzolkin-loop-main-ladder
title: Tzolk'in MAIN-size swap and self-play ladder (genm0001-genm0004)
area: tzolkin
kind: run
status: done
started: 2026-09-14 18:04
ended: 2026-09-21 02:33
machine: mac
asked_by: user
recorded: reconstructed (rs/data.nosync/loop logs + status.json, LADDER.jsonl, races files, session transcript 7b34400e, commit 6242a94)
related: [2026-09-11-tzolkin-loop-small-ladder, 2026-09-22-tzolkin-loop-final-deep-races, 2026-09-10-infra-icloud-replay-loss]
---

## Question
The small (width 384, 4 blocks) net had plateaued at gen0025. Does a bigger net
(MAIN: width 512, 6 blocks, ~4.3M parameters) reopen the self-play ladder, and
where does it plateau? The user asked on 2026-09-14: "Let's say 0025 plateaus -
what's the takeaway? … Can we use 0025 to train an even more capable model or do we
try a new approach? (I think a new approach is unlikely at this point.)", then
"Yeah do that. Prepare a small sim as well". If MAIN also plateaued quickly, that
would be evidence the recipe, not just the net size, was exhausted.

## Setup
- Code (run uncommitted, committed afterwards in 6242a94 on 2026-09-23):
  `rs/tools/ladder.py --size {small,main}` (reads a checkpoint's width from its
  safetensors metadata; warm-starts only across matching sizes, so the first MAIN
  generation trains **from scratch** on gen0025's self-play, per `train/arch.py`:
  "the swap to main is a from-scratch retrain, not net surgery"); genm naming
  (`train.py --name genm0001`, `parse_gen`); `--races` with MAIN default
  `prev,anchor`; `train_forever.py --size`.
- Pre-launch checks (results used as the go-ahead), verbatim in `code/`:
  `main_swap_smoke.py` toy run, 5/5 PASS (train from scratch, export, real
  container, width 512, arena loads it) and `ladder.py --dry-run` for both sizes
  (`code/main_swap_and_dryrun.txt`); genm naming and pruning/plateau checks on
  `genm` ids (`code/genm_naming_checks.txt`); race-trim checks
  (`code/race_trim_checks.txt`).
- Launch: a LaunchAgent (`code/com.simon.tzolkin.trainforever.plist`) running
  `caffeinate -ims python3.12 tools/train_forever.py --size main --games 16000 --steps 8000 --selfplay-concurrency 48`
  (the user did not want a Claude-session process; launchd instead of nohup).
  Knobs changed from small, at the user's request to "bump the games and what is the
  fix for the other knob": games 8,000 → 16,000 (~1.5M records), steps 4,000 → 8,000
  (first gen from scratch), self-play games in flight 24 → 48 (to fill eval batches
  past 32).
- Per generation: self-play `mcts:2048:<newest>@0.5:cp=0.06,pri=eval`; train 8,000
  steps lr 0.002 batch 1024×4 on CPU; races with the pinned arena. genm0001 ran all
  four races; from genm0002 on only `prev` and `anchor`, after the user asked "do we
  really need all three of the other races … Cutting two them could save a lot of time"
  (the 8192-sim `champ`/`greedy` races were deferred to the final net).
- Scale/cost: genm0001 1,842 min; genm0002–4 ~2,400 min each (self-play 19.3 h with
  the small gen0025 as player, ~31 h once the MAIN net played; train ~27 min; prev
  race ~5.4 h, anchor ~3.7 h). 152 h unattended in total.

## Decision rule
Same stopping rule as the small ladder, set before launch: converged when two
consecutive freshly built generations fail to clearly beat their predecessor at
100 blocks (CI lower bound ≤ 0). Interpretation agreed beforehand: if the vs-prev
column reopens after the swap, keep climbing; if MAIN also plateaus quickly, the
recipe is tapped out.

## Results
From `results/LADDER.jsonl` and `results/status.json` (race files in `results/`):

| gen | published | vs prev (100 bl) | vs p2000 anchor (100 bl) | vs old champion (40 bl) | vs heuristic:full (40 bl) | mean score of the self-play it trained on | final held loss |
|---|---|---|---|---|---|---|---|
| gen0025 (small, start) | 09-14 | −0.21 ± 0.61 | +5.19 ± 0.67 | – | – | – | – |
| genm0001 | 09-16 00:46 | **+2.13 ± 0.69** (vs gen0025) | +7.95 ± 0.69 | +21.60 ± 1.26 | +30.41 ± 1.17 | +55.4 (gen0025 games) | 3.430 |
| genm0002 | 09-17 17:45 | **+0.74 ± 0.63** | +9.24 ± 0.66 | – | – | +58.6 | 3.267 |
| genm0003 | 09-19 10:24 | −0.21 ± 0.60 | +9.92 ± 0.68 | – | – | +59.9 | 3.319 |
| genm0004 | 09-21 02:33 | −0.22 ± 0.61 | +9.80 ± 0.66 | +21.81 ± 1.03* | +31.48 ± 1.25* | +60.3 | 3.246 |

\* measured afterwards by 2026-09-22-tzolkin-loop-final-deep-races.

- Self-play speed: 0.23 games/s with gen0025 (small) as player at 48 in flight (was
  0.15 at 24), 0.14–0.15 games/s with MAIN as player.
- First MAIN train from scratch took 26.9 min (estimate had been 1–3 h).
- Stop: `converged: genm0003 and genm0004 both failed to clearly beat their predecessor at 100 blocks`
  (2026-09-21 02:33), exit 0, 0 failures. The agent's mid-run forecast (genm0005 by
  Sep 22) was wrong only because it converged earlier.

## Verdict
The swap worked: genm0001 beat the plateaued small net by +2.13 ± 0.69, larger than
the small ladder's last three steps combined, and every fixed reference moved
(anchor +5.19 → +7.95, champion +18.30 → +21.60, heuristic:full +26.74 → +30.41).
One more generation improved (genm0002 +0.74), then genm0003 and genm0004 were flat
and the rule stopped the run. genm0003 and genm0004 are statistically tied on the
anchor (+9.92 vs +9.80); genm0004 was taken as the final net. Caveat: each
generation's prev/anchor race is a single 100-block race; the plateau call is
"no clear gain", not "no gain".

## Next
- Final headline races on genm0004: 2026-09-22-tzolkin-loop-final-deep-races.
- genm0004 became the reference Tzolk'in net (later used by the `tui --explain`
  work and by the Architecture restart test, 2026-12-14-tzolkin-arch-restart-test).
- Ideas floated but not run: a still bigger net, more games per generation,
  stronger self-play sims (closer to the 8192 the net ships at). Not worth repeating
  the same recipe at the same size without one of those changes.
- The LaunchAgent `com.simon.tzolkin.trainforever` was left installed; it starts at
  every login, sees the converged state and exits (supervisor.log shows this on
  09-24, 09-29, 10-07, 10-09, 11-11, 11-18, 11-25 and 12-10). Harmless, but
  `launchctl bootout gui/501/com.simon.tzolkin.trainforever` removes it.

## Sources
- `rs/data.nosync/loop/supervisor.log`, `console-main.log`, `state.json`, `status.json`, `genm000{1..4}.log` (self-play summaries, HELD lines, stage timings), `rs/data.nosync/races/LADDER.jsonl`, `genm000*-{prev,anchor,champ,greedy}.jsonl`, checkpoint metadata `rs/data.nosync/net/ckpt/genm000*.json` (width 512, 6 blocks). Certain.
- Session transcript `7b34400e-…jsonl`, 2026-09-14 01:16–22:19 UTC (the user's questions, swap design, smoke, launch, knob choices), 2026-09-15 00:32–00:38 (race trim), 2026-09-16 (genm0001 verdict, genm0002 average score), 2026-09-22 23:50 (convergence report). Certain.
- Commit 6242a94 (all the code, committed after the run). Certain.
- Memory note `memory/training-campaign.md`. Certain.
