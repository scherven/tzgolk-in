---
id: 2026-12-20-mtg-phase-ai-blue-trace
title: Traced phase-AI games — do blue cards resolve correctly, and when does phase cast instants?
area: mtg
kind: probe
status: done
started: 2026-12-20 23:07
ended: 2026-12-21 00:17
machine: mac
asked_by: user
recorded: reconstructed (mtg/data.nosync/blue-trace, PLAY_NOTHING_REPORT.md, transcript 4a81ad7f; see Sources)
related: [2026-12-20-mtg-heur-blue-diagnosis, 2026-12-20-mtg-phase-ai-timing-rule, 2026-12-20-mtg-phase-ai-why-probe, 2026-12-21-mtg-phase-ai-noeffect]
---

## Question
The user asked: "Trace blue cards in phase". Do counterspells, bounce and flashback resolve correctly in phase's engine? If so, what does phase's AI do with instant-speed cards? This decided between an engine bug and a player problem behind blue's gap.

## Setup
- Binary `mtg/data.nosync/heur-lab/bin/mtg`, later mtg4, mtg6 and mtg7. Command: `run --format set:FDN --trace`.
- Traces, all in `mtg/data.nosync/blue-trace/` (about 1 GB in total):

  | File | Agents | Rooms | Seed | Script |
  |---|---|---|---|---|
  | t1.jsonl | `phase:hard:play=1:hdraft*8` | 6 | 777 | `code/trace_t1.sh` |
  | t2.jsonl | same | 30 | 778 | `code/trace_t2.sh` |
  | net.jsonl | `net:play=bridge/nets/play-accepted-c01*8` | 30 | 778 | `code/trace_net.sh` |

  - t3 (timing rule) is in 2026-12-20-mtg-phase-ai-timing-rule.
  - t4 and t5 (no-effect check) are in 2026-12-21-mtg-phase-ai-noeffect.
- Analysis, uncommitted:
  - `code/bluetrace.py`: narrates each cast of named cards, with the board before and after;
  - `code/timing.py`: instant and flash casts by own or opponent turn and by phase step;
  - `code/aetherize_scan.sh`: every Aetherize and Time Stop cast;
  - `waste.py`, in 2026-12-21-mtg-phase-ai-noeffect: casts that changed nothing.

## Decision rule
None.

## Results
36 phase rooms (t1 + t2):
- Resolve correctly:
  - Essence Scatter (17 casts), Refute and An Offer You Can't Refuse counter in response;
  - Think Twice draws, and its flashback works;
  - Uncharted Voyage sends the target to top or bottom;
  - Run Away Together and Extravagant Replication resolve.
- Flash creatures: 0 of 170 blue ones were cast on the opponent's turn; at most 6% for other colours.
- Aetherize: all 20 casts did nothing. Most were in phase's own upkeep, one bounced its own creature, and none came during the opponent's attack.
- Time Stop: all 4 casts were on its own turn with an empty stack, so it ended its own turn.
- Only counterspells are cast on the opponent's turn.

Wasted instant casts (`waste.py`, same seeds):

| Agent | Instant casts | Wasted | Flash creature casts | Wasted |
|---|---|---|---|---|
| phase, t2 (30 rooms) | 869 | 83 (9.6%) | 318 | 0 |
| play net, net.jsonl (30 rooms) | 1,684 | 43 (2.6%) | 273 | 0 |

- Phase's top wasted cards: Hidetsugu's Second Rite 26, Divine Resilience 24, Inspiring Call 12, Aetherize 10.
- Neither agent casts flash creatures on the opponent's turn.

## Verdict
The engine is fine and the player is the problem. Phase's AI plays instant-speed cards at sorcery speed, often into nothing. Blue has the most such cards, so it loses most. The play net wastes a quarter as much.

## Next
- The user said "Add timing rule" → 2026-12-20-mtg-phase-ai-timing-rule.
- Then "what was causing it…" → 2026-12-20-mtg-phase-ai-why-probe.
- Then the no-effect check → 2026-12-21-mtg-phase-ai-noeffect.

## Sources
- `mtg/PLAY_NOTHING_REPORT.md` (6d09f08), the wasted-instants table.
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`, 2026-12-21 04:06–05:17 UTC:
  - the trace commands are copied to `code/`;
  - the trace summary is the assistant message at 04:10;
  - the waste.py output is in a Bash result at 05:12.
- Scripts are from `experiments/recovered/scratch/619014157578/scratchpad/`.
- High confidence.
