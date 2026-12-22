---
id: 2026-12-09-brass-local-max-probes
title: Is 4p-b stuck in a local maximum? Habits and play-out probes around i700
area: brass
kind: probe
status: done
started: 2026-12-09 15:07
ended: 2026-12-09 15:31
machine: mac
asked_by: user
recorded: reconstructed (brass/docs/local-maximum.md, transcript d34fba56)
related: [2026-12-09-brass-4p-cotton-plan, 2026-12-09-brass-existing-net-tests]
---

## Question
The user: "Any other oddities in the net? Actions it refuses, or actions it always does? I remember you saying it always starts with scout - isn't that a bit odd?" then "To me this looks like a bit of a local maximum ... double rail links and pottery iii are high-leverage moves ... it's not always correct to scout into double-develop", and "Remember, pottery ii is often developed."

## Setup
- Net: 4p-b around i700, four copies per game. Scripts (`odd.py`, `grab.py`, `probe.py` and inline probes) are verbatim in `code/session_commands.sh`; they drive committed binaries (`brass-sp`, later `disagree.rs`/`habits.rs` in `ed61307`).
- 24 argmax games for habits; play-outs at sampled positions, 150–200 per candidate move, paired, net plays every seat afterwards; 1,000-game lineups for a forced "fast opener" plan and an untrained Pottery plan (plan 3: build Pottery I, develop Pottery II away, build Pottery III).

## Decision rule
None set.

## Results
See `brass/docs/local-maximum.md` (`ed61307`) for the full table. Headlines:
- Round-1 scout 57%; scout best or tied on all 6 tested deals; other link openings −2 to −8, early builds −14 to −27 VP.
- Double rail links 2.06 per player-game, taken every time affordable: not a gap (an earlier count of 0.2 was wrong, it missed the follow-up decision).
- Pottery III never built or even legal in 24 games; Pottery II moves 0 to −11 VP vs the net's choice; Pottery II developed away only 0.04 per player-game.
- Forced fast opener: alone −4.5 VP; one normal seat among 3 fast openers +6.2 VP.
- Loans 3.5 per player-game; alternatives 0 to −22 VP (one exception +4.5).
- 96% of sellable tiles are sold by game end; it just builds few of them.
- Untrained Pottery-plan seat completes 2.9 of 3 steps and finishes 31 VP behind.

## Verdict
Plausible local maximum (monoculture field, long chains never paid out, circular self-evaluation), but these probes can't settle it: play-outs use the net's own follow-up, so they undervalue lines it never plays.

## Next
The user rejected forced-plan curricula and asked to "extend the early training code"; this produced `selfplay/LEAGUE.md` and the tests in [2026-12-09-brass-existing-net-tests], exploiters, styles, league and the Pottery restart test.

## Sources
`brass/docs/local-maximum.md`; transcript d34fba56 20:07–20:31Z Dec 9 (commands and outputs in `code/` and `results/session_outputs.txt`). High confidence for the doc numbers; the inline scripts include some source edits made along the way, which are in later commits.
