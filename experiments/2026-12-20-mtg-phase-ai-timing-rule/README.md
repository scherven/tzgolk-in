---
id: 2026-12-20-mtg-phase-ai-timing-rule
title: Text timing rules (flash on opponent's turn, Aetherize only vs attackers, Time Stop only in response) — A/B for heuristic, phase and the play net
area: mtg
kind: arena
status: done
started: 2026-12-20 23:18
ended: 2026-12-21 03:30
machine: mac
asked_by: user
recorded: reconstructed (run folders timing-ab and net-timing, PLAY_NOTHING_REPORT.md, transcript 4a81ad7f; rooms re-scored; see Sources)
related: [2026-12-20-mtg-phase-ai-blue-trace, 2026-12-21-mtg-phase-ai-noeffect, 2026-12-20-mtg-timing-rules-ab]
---

## Question
The user asked: "Add timing rule". Does a wrapper rule that stops do-nothing instant-speed casts and holds flash creatures make the heuristic and phase win more, and close the blue gap? Later: does it help the play net?

## Setup
- Code:
  - commit 5b512c7: `mtg/room/src/timing.rs`, with agents opting in via `:timing`;
  - commit ffada65: `net:...+timing`.
- The rules:
  - flash creatures are held on your own turn and cast at the opponent's end step;
  - Aetherize-style spells (affect only attacking creatures, no target) only while the opponent is attacking;
  - "end the turn" spells only against an opponent's spell or attack.
- Check run: 20 traced phase rooms with the rule on (`blue-trace/t3.jsonl`, `code/trace_t3_timing.sh`).
- trainctl job `timing-ab` = `lab_job.py mtg/data.nosync/timing/steps.json` (`code/timing-steps.json`), binary `heur-lab/bin/mtg4`, 8 threads:
  - ab-heur: `heuristic:timing*4,heuristic*4`, 3,000 rooms, seed 3001;
  - ab-phase: `phase:hard:play=1:hdraft:timing*4,phase:hard:play=1:hdraft*4`, 600 rooms, seed 3002.
- trainctl job `net-timing` (`code/net-timing-steps.json`), binary `mtg8`. Step net-timing: `net:play=c01+timing*4,net:play=c01*4`, 1,500 rooms, seed 7002. (The net-noeffect step is in 2026-12-21-mtg-phase-ai-noeffect.)
- Scoring: `code/agentwr.py` for head-to-head, and `code/abcolour.py` for head-to-head plus per-colour.
- Phase-AI arm: phase with and without the rule.

## Decision rule
None written. Implicitly: keep the rule for an agent if it wins more than 0.5 beyond the CI, and check whether blue's win rate rises.

## Results
- Traces with the rule (t3): about 80% of flash creatures were cast on the opponent's turn (before: 0%). Aetherize was cast only during the opponent's attack, and Time Stop only in response.

| A/B (rule seats vs plain seats) | Win | Games |
|---|---|---|
| heuristic +timing | 0.508 ±0.006 | 24,109 |
| phase +timing | 0.495 ±0.016 | 3,826 |
| play net c01 +timing | 0.500 ±0.009 | 11,929 (re-scored 2026-12-21; the report's 0.499 ±0.010 came from a partial file) |

Per-colour win rates, rule vs plain:

| Colour | Heuristic +timing | Heuristic plain | Phase +timing | Phase plain |
|---|---|---|---|---|
| U | 0.446 | 0.431 | 0.448 | 0.456 |
| G | 0.569 | 0.556 | 0.520 | 0.509 |
| W | 0.522 | 0.517 | 0.547 | 0.566 |

## Verdict
- A small real gain for the heuristic (+0.8 points, blue +1.5).
- Nothing for phase or for the play net.
- The rule forces timing but doesn't make holding a card valuable. Phase's waste comes from its scoring (see 2026-12-20-mtg-phase-ai-why-probe).

## Next
- The user asked why the waste happens → 2026-12-20-mtg-phase-ai-why-probe.
- The generic no-effect check replaced these text rules → 2026-12-21-mtg-phase-ai-noeffect.
- Don't add more card-text timing rules for phase.

## Sources
- `mtg/PLAY_NOTHING_REPORT.md` (6d09f08).
- `mtg/data.nosync/runs/{timing-ab,net-timing}`; `mtg/data.nosync/{timing,net-timing}/*.jsonl`. net-timing was re-scored on 2026-12-21 with agentwr.py.
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`:
  - user "Add timing rule" at 2026-12-21 04:14 UTC;
  - abcolour output at 04:52 and 05:12 UTC;
  - net-timing at 08:25 UTC.
- Another agent created the folder `2026-12-20-mtg-timing-rules-ab` for the same experiment (no README when this was written); merge or delete one.
- High confidence.

- Merged from the duplicate record `2026-12-20-mtg-timing-rules-ab` (written by another backfill agent): its extra code/results files were copied here and its README was folded into this one; see git history (commit before this merge) for its text.
