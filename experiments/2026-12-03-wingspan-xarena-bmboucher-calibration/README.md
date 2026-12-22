---
id: 2026-12-03-wingspan-xarena-bmboucher-calibration
title: xarena: bridge to bmboucher/wingspan's 2-player net, calibrated in our engine
area: wingspan
kind: test
status: done
started: 2026-12-03 ~11:30
ended: 2026-12-03 14:30
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-03-wingspan-c2-ladder-runs]
---

<!-- wingspan-backfill -->

## Question

The user: "can we play our ai against publicly available ones (e.g. https://github.com/keithgw/wingspan)?" (2026-12-03 11:29 local), then "yes, let's do that, and then we can start training the 2-player net after the bridge works." (11:33). Only bmboucher/wingspan (MIT, core set, all powers, bundled 2p net) was strong enough; keithgw/wingspan is a toy. The question: can their net play inside our engine faithfully, and how far is our best search from it?

## Setup

- Code: `src/bin/xarena.rs`, `src/xbridge.rs`, `tools/xbridge/bridge.py` (committed later in `f6ebb53`, 2026-12-06; they ran uncommitted on 2026-12-03). Our engine referees; their net chooses through the bridge; a decision their encoder cannot express falls back.
- Their repo and venv: `~/Documents/GitHub/ext.nosync/bmboucher-wingspan` (third-party code, MIT; not copied here). See `wingspan/tools/xbridge/README.md`.
- Calibration: their net vs itself in our engine, 200 games. Then `mcts:200:rollout` (20 games) and `mcts:2000:rollout` (10 games) vs their net; `c2b gen7 at 200 sims` (100 games).
- Uncommitted commands recovered from the session transcript: `code/transcript_xarena_cmds.sh` (xarena calibration and benchmark commands, with the bridge edits made between them).

## Decision rule

Calibration passes if their self-play score in our engine matches their engine (~87.7) and fallbacks are rare.

## Results

| test | games | their score | our score | our margin ± 95% | fallback rate |
|---|---|---|---|---|---|
| calibration: their net vs itself | 200 | 87.6 ± 1.2 (seats 87.2 / 87.9) | — | — | 0.10% |
| smoke | 16 | 93.6 | 46.9 | −46.7 ± 9.2 | 0.08% |
| `mcts:200:rollout` | 20 | 90.9 | 60.2 | −30.7 ± 7.9 | 0 |
| `mcts:2000:rollout` | 10 | 91.3 | 75.4 | −15.9 ± 8.0 | 0 |
| c2b gen 7 at 200 sims | 100 | 91.8 | 66.2 | −25.7 ± 4.0 | 0.07% |

Their engine's own self-play average: 87.7 (memory note), so the bridge is faithful.

## Verdict

Calibrated: 87.6 in our engine vs 87.7 in theirs, 0.1% fallbacks. Our strongest non-net agent lost by 16–31 points. It was the first yardstick that did not saturate, and it became the main metric for every 2-player run.

## Next

The user decided: "okay. train a net on 2-player core games." (11:54), and "no, I want only self-play" (13:02): their net is a benchmark only, never a teacher or data source. Per-generation xarena via `tools/xarena_watch.py` in `2026-12-03-wingspan-c2-ladder-runs` and later runs.

## Sources

- `wingspan/data.nosync/xarena/*.summary.json` (certain; file times 2026-12-03 11:47–14:29).
- session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored) (2026-12-03 11:29–13:02 local); memory `xbridge-external-ai.md`; `wingspan/tools/xbridge/README.md`.

