---
id: 2026-12-14-tzolkin-arch-stored-games
title: Architecture in 64,000 stored Tzolk'in self-play games, and the evaluator's price error (trackstats, archfit)
area: tzolkin
kind: analysis
status: done
started: 2026-12-14 14:46
ended: 2026-12-14 14:55
machine: mac
asked_by: user
recorded: reconstructed (session transcript 8a8c5622, commit 23c9217, rs/docs/ARCH-RESTART.md)
related: [2026-12-14-tzolkin-arch-restart-test, 2026-09-14-tzolkin-loop-main-ladder]
---

## Question
Does the trained Tzolk'in AI avoid the Architecture track, and if it does, is that
because the strategy is weak or because the search misprices it? The user asked
(2026-12-14) about "the local maximum thing. this reminds me of while training
tzolkin the ai would refuse to upgrade the agriculture technology. do you think these
games are just not balanced or are there subtleties that are being missed? … go deep",
then "now set up the same test for tzolk'in architecture". This analysis of existing
games came first and shaped the restart test.

## Setup
- Code (written in this session, committed in 23c9217): `rs/src/bin/trackstats.rs`
  (per track and level: share of seats, margin over the other three seats, day first
  reached, buildings; table by day first reached; `--split` scores the moment a level
  ≥ 2 is first reached with the net alone, the hand-written `eval::heuristic` alone,
  the search's root value, and the actual result, all in tanh(points vs table mean /
  25)); `rs/src/bin/archfit.rs` (mean residual of the heuristic evaluator by
  Architecture level and day bin, relative to level 0; fit on some sets, check on an
  unseen one); `phase::ARCH_REPAIR` (the fitted table).
- Commands: `target/release/trackstats data.nosync/replay-gen0025 data.nosync/replay-genm000{1,2,3}`,
  the same with `--split` (each set scored by the net that played it, which had not
  trained on it), and `archfit replay-gen0025,replay-genm0001,replay-genm0002 replay-genm0003`.
- Inputs: the four stored replay sets of the MAIN ladder, 16,000 games each, 64,000
  games / 256,000 seats, mean score 58.5; players gen0025, genm0001, genm0002, genm0003
  at 2048 sims with the `@0.5` net/heuristic blend.
- Cost: seconds (`--split` 10.5 s).

## Decision rule
none set (descriptive). Used to decide what the restart test should separate.

## Results
Outputs: `results/trackstats-output-2026-12-14.txt`, `results/archfit-output-2026-12-14.txt`.

Architecture, by final level (share of seats / margin over the other three ± 95 % /
mean day reached / buildings): L0 66.6 % +1.00 ±0.05; L1 19.6 % −1.87 ±0.09 day 12.0;
L2 6.7 % −3.14 ±0.15 day 21.4; L3 7.0 % −1.21 ±0.14 day 22.1, 5.3 buildings. For
comparison, level 3 of Agriculture and Extraction is reached by 0.1 % of seats,
Theology 0.7 %.

Level 3 of Architecture, by the day first reached (margin ± 95 %, n seats):

| day reached | n | margin | net alone | heuristic alone | search | actual |
|---|---|---|---|---|---|---|
| 0–5 | 117 | **+9.1 ± 1.8** | +0.038 | −0.203 | −0.096 | +0.251 |
| 6–9 | 136 | +3.7 ± 1.6 | +0.028 | −0.296 | −0.140 | +0.103 |
| 10–13 | 97 | +3.4 ± 1.8 | −0.015 | −0.287 | −0.148 | +0.097 |
| 14–17 | 1,911 | +1.5 ± 0.4 | −0.007 | −0.249 | −0.099 | +0.043 |
| 18–21 | 3,326 | −0.8 ± 0.3 | −0.028 | −0.158 | −0.064 | −0.022 |
| 22–27 | 12,453 | −1.9 ± 0.2 | −0.042 | −0.097 | −0.054 | −0.054 |

So 0.9 % of seats hold level 3 by day 17 and 0.14 % by day 13.

archfit (heuristic residual relative to level 0, fit on gen0025+genm0001+genm0002,
check on genm0003): level 3 at days 14–17 +0.299 in the fit sets and +0.306 on the
unseen set; days 0–5 +0.524 (n 57) vs +0.449 (n 27). The fitted table became
`ARCH_REPAIR` (level 3 row: 0.516, 0.462, 0.394, 0.315, 0.169, 0.051 by day bin).

## Verdict
The strong nets do max Architecture (7 % of seats), but late; the open question is
**early** Architecture. The few seats that got level 3 early did well (+9.1 by day 5),
but that is an association: they may have had good deals or tiles. At those moments
the search expected a below-average result, and most of that error is in the
hand-written half of the leaf value, not the net (net alone ≈ +0.03, heuristic ≈
−0.2 to −0.3, actual +0.1 to +0.25). Training the net cannot remove that half's error.
The error is stable on an unseen set, so a fixed correction is plausible.
Unverified: archfit's "check, repaired" table in the only recorded run was identical
to "as shipped" (probably because the table was not yet in `phase.rs`; inferred), so the repair's
effect on residuals was never shown.

## Next
- Led to the pre-registered restart test 2026-12-14-tzolkin-arch-restart-test, which
  separates "evaluator's price" from "net's lack of practice".
- Earlier, cruder evidence on research value (greedy one-ply agent, free vs forced
  tracks) is in `rs/docs/FINDINGS-research-value.md`; it is not part of this record.
- A first trackstats run merged games across replay dirs because game ids repeat
  between generations (reported 16,000 games for 64,000); it was fixed by keying on
  (dir, id) before any number above. Don't reuse numbers from an uncorrected build.

## Sources
- Session transcript `8a8c5622-6c91-4a09-a83c-1baa00ef3eda.jsonl`, 2026-12-14 19:01–20:06 UTC (14:01–15:06 local): the user's questions, trackstats/archfit runs and outputs, and the session summary that lists the corrected numbers. Certain.
- `rs/docs/ARCH-RESTART.md` "What stored games already say" and "The repair". Certain.
- Commit 23c9217 (`trackstats.rs`, `archfit.rs`, `phase.rs` ARCH_REPAIR). Certain.
