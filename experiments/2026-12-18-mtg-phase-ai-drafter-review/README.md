---
id: 2026-12-18-mtg-phase-ai-drafter-review
title: Phase's drafter and builder reviewed (10 all-phase rooms, mixed pods vs our heuristic)
area: mtg
kind: test
status: done
started: 2026-12-18 23:26
ended: 2026-12-18 23:41
machine: mac
asked_by: user
recorded: reconstructed (mtg/HEURISTIC_PLAN.md, analyze.py output in transcript 4a81ad7f, scratchpad; see Sources)
related: [2026-12-18-mtg-phase-ai-walkthrough, 2026-12-18-mtg-phase-ai-fair-play]
---

## Question
The user asked: "Can phase draft. If so can we run a full phase draft or maybe 10 and look at its strengths and weaknesses". They had also just said "Let's also fold in phases ai as another baseline whenever we run a test." The answer decided whether phase's drafter and builder are a foundation or only a baseline.

## Setup
- Code:
  - commit c7a73ba: the room's `phase[:DIFFICULTY][:play[=K]]` agent (`mtg/room/src/phase_agent.rs`):
    - the pick rule is ported from phase's private `draft-wasm` bot (about 40 lines);
    - builds use phase's `suggest_deck`, compiled straight from source;
  - the same commit added 256 MB room thread stacks.
- Uncommitted analysis: `code/analyze.py`, from the scratchpad. It reports per agent:
  - match W-L, lands and nonbasics, creatures, curve, colours and splash;
  - mean 17Lands GIH of the deck;
  - better on-colour sideboard cards;
  - the share of picks that were the best-GIH card.
- Commands: `code/run_10_rooms.sh` and `code/run_mixed.sh`, FDN, seed 4242, iter binary.
  1. `phase:hard:play*8`, 10 rooms, traced;
  2. `heuristic*8`, 10 rooms;
  3. `phase:hard:play*4,heuristic*4`, 10 rooms. The first try crashed with a stack overflow; it was rerun with `RUST_MIN_STACK=268435456`;
  4. `phase:hard*4,heuristic*4`, 40 rooms. Phase drafts and builds; both sides play with our heuristic.
- `play` here is phase's perfect-information search, so it cheats.
- Data: `/private/tmp/claude-501/s/619014157578/scratchpad/phase/{phase,heur,mixed,mixdraft}.jsonl`. These are scratchpad only, at risk of cleanup. phase.jsonl is 120 MB.

## Decision rule
None written down. Implicitly: if phase's draft and build lose to our heuristic when play is held equal, they are baselines only.

## Results
Full output is in `results/analyze_output.txt`.

| Pod | Phase match win rate |
|---|---|
| 4 phase vs 4 heuristic, everyone plays with our heuristic (40 rooms, 478 matches) | **0.473** (226–252, ±4.5) |
| 4 phase also playing (perfect information) vs 4 heuristic (10 rooms, 120 matches) | **0.583** (70–50, ±9) |

Deck shape, phase vs heuristic, from the mixdraft pods:

| | Phase | Heuristic |
|---|---|---|
| 2-drops per deck | 6.5 | 4.8 |
| 6+ drops per deck | 1.3 | 2.0 |
| Nonbasic lands per deck | 1.5 | 0 |
| Splash cards per deck | 1.23 | 0 |
| Deck mean GIH | 0.547 | 0.540 |
| Better on-colour sideboard cards per deck | 8.5 | 7.5 |

Other findings:
- In the all-phase rooms, 127 of 160 decks splashed off-colour gold cards with one basic per splash colour.
- Phase passes cheap removal. Average pick: Stab 12.1, Burst Lightning 8.9. Its curve bonus gives mana value 1 nothing.
- It takes splashy cards early: Seismic Rupture at average pick 1.1.
- Its best-GIH pick share matches our heuristic's (P1p1–5: 0.18 vs 0.17).

## Verdict
Phase's drafting and building are no better than our toy heuristic (0.473). Its edge is play, and that play sees hidden cards. The higher deck GIH didn't turn into wins. Phase's drafter and builder are baselines only.

## Next
- Ranked builder fixes:
  1. Karsten source counts;
  2. removal with diminishing returns;
  3. creature and 2-drop quotas;
  4. land count from the curve.
- The fair-play question went to 2026-12-18-mtg-phase-ai-fair-play.
- Don't use phase's draft scorer or its splash logic.

## Sources
- `mtg/HEURISTIC_PLAN.md`, section "Phase's drafter reviewed" (commit ef90d4b).
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`, 2026-12-19 04:22–04:42 UTC:
  - user quotes;
  - the runs (Bash 04:27 and 04:39);
  - analyze.py output (04:39 and 04:41).
- The splash and pick-number details come from the plan doc. Their computation isn't in the copied output, so they're inferred from the doc only.
- High confidence on win rates.
