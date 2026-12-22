---
id: 2026-12-16-brass-pottery-oracle
title: Pottery follow-up step A, search as the oracle for Pottery III (built, never run)
area: brass
kind: probe
status: planned
started: 2026-12-16 09:51
ended: unknown
machine: mac
asked_by: user
recorded: reconstructed (bench/pottery-oracle.log, LEAGUE.md, transcript d34fba56)
related: [2026-12-14-brass-pottery-restart, 2026-12-12-brass-search-on-styles]
---

## Question
After the restart test failed to teach Pottery III: is there anything to learn? Restart nets end with ~12 Pottery VP after building III, of a possible 21. Either III usually can't be sold from those positions, or the net doesn't see how. Search (+8 to +10 VP over the plain net) is the oracle. The user: "okay plan that out", then "Yes, build it".

## Setup
- Code: `0ec7a3b` (`brass/tools/pottery_oracle.py`; `route.rs --agent SPEC`; `brass::engine::sell_blocker`; search follows forced plans in `selfplay/src/runner.rs`).
- Plan: on the 1,000 held-out positions per cell (`brass/data.nosync/starts/pottery-eval.jsonl`), with `inits/4p-cont-final`: plain net in the followed seat (cells III just built, III legal, Pottery I built), search 64 sims (same cells), search 256 sims (III just built). Record per free game whether III was sold and, if not, the blocker (no link to a pottery merchant, no beer, spaces taken, game ended). Expected ~1 h.
- Queued as service `brass-pottery-oracle` after brass-cont-next. A 6-position smoke test ran in 30 s.

## Decision rule
Written in LEAGUE.md before running: (1) room to sell: from "III just built", search (better of 64/256) gets ≥ 2 more Pottery VP than the plain net; (2) route worth it: from "III legal", search's forced − free ≥ −1 VP (plain net −6); (3) search wants it: from "III legal", free search builds III ≥ 10× as often as the net and in ≥ 3% of games. 1, 2, 3 fail → treat III as weak here and stop; 1 passes, 2 fails → sellable but too costly; 1 and 2 pass → blind spot, go to step B (starts cut a few moves before search's sales, or 50% starts in a short branch). Caveat: search shares the net's value head.

## Results
None. The log shows only "waiting for brass-cont-next to stop" (09:51) and "stopped; start again to resume" (11:13 Dec 16): it was held when the user said "stop the training". The smoke test hinted that most unsold Pottery III never got a link to a merchant that buys pottery (6 positions, not meaningful). `results/pottery-oracle.log`.

## Verdict
Not run. The question is open.

## Next
To run it: `launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/com.selfplay.brass-pottery-oracle.plist` (or `python3.12 brass/tools/pottery_oracle.py`). Note that checkpoint thinning on 2026-12-16 kept every net named in tools, so `4p-cont-final` should still exist; check before running.

## Sources
`brass/data.nosync/bench/pottery-oracle.log`, `bench/pottery-oracle/` (empty); `selfplay/LEAGUE.md` "Pottery follow-up"; transcript d34fba56 14:45–14:51Z and 16:13–16:15Z Dec 16. High confidence that it never ran.
