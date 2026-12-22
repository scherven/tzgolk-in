---
id: 2026-12-20-mtg-phase-ai-why-probe
title: Why phase casts Aetherize into nothing — probe --why replays of phase's scoring
area: mtg
kind: probe
status: done
started: 2026-12-20 23:22
ended: 2026-12-20 23:29
machine: mac
asked_by: user
recorded: reconstructed (PLAY_NOTHING_REPORT.md, transcript 4a81ad7f; see Sources)
related: [2026-12-20-mtg-phase-ai-blue-trace, 2026-12-21-mtg-phase-ai-argmax, 2026-12-21-mtg-phase-ai-deep-search, 2026-12-21-mtg-phase-ai-noeffect]
---

## Question
The user asked: "what was causing it to cast aetherize in its own upkeep. like can it not predict that it will do more in a future state. doesn't it know that it's bad to spend 4 mana to do nothing. like this seems like something worth doing more than a bandaid for". Find the term in phase's decision that makes a do-nothing cast win, so the real fix can be chosen.

## Setup
- Code: commit 4d2b80d, `room probe --why DIFFICULTY`. It replays a recorded game to a decision and shows:
  - phase's ranked candidate scores and its decision trace;
  - the static eval after each candidate;
  - null trace weights read as NaN.
- Input: traced phase games `mtg/data.nosync/blue-trace/t2.jsonl`.
- Commands: `code/probe1.sh`, `code/probe4.sh` and `code/probe_veryhard.sh`. They probe four Aetherize-in-own-turn decisions (rooms 3, 6, 13, 27) on Hard and VeryHard.

## Decision rule
None.

## Results
1. **No policy fires.** Every tactical policy scored 0 for both "cast Aetherize" and "pass".
2. **Phase's static eval is right.** After the cast resolves, the position is 2.5 points worse (one card gone).
3. **Search reverses it.** Search depth (Hard about 3 plies / 48 nodes) leaves the cast's score unchanged but moves pass's score a lot:

   | Decision | Pass, Hard | Pass, VeryHard | Useless Aetherize |
   |---|---|---|---|
   | Room 6 | −4.8 | −4.8 | +1.4 |
   | Room 13 | 26.4 | 33.8 | 25.7 |
   | Room 3 | 15.8 | 23.3 | 23.6 |

4. **Softmax sampling finishes it.** At T=0.5 the useless cast is picked about 20% of the time even when pass leads by 0.7. With 8+ priority stops per turn, a held Aetherize is thrown away within a turn or two.

- The root cause: a card in hand is worth a flat ~2.5 points, with no option value, and a 3-ply search never reaches the opponent's combat.
- One case wasn't pure waste: it triggered Balmor with the opponent at 2 life.

## Verdict
Phase can't see future value of held cards. Its noisy pass score plus softmax sampling throws them away. Fixes in order of depth:
1. a generic no-effect check;
2. argmax;
3. a learned value (the play net);
4. reporting it upstream to phase.

## Next
- The user said "Test argmax first" → 2026-12-21-mtg-phase-ai-argmax.
- "what about just like way deeper search?" → 2026-12-21-mtg-phase-ai-deep-search.
- No-effect check → 2026-12-21-mtg-phase-ai-noeffect.

## Sources
- `mtg/PLAY_NOTHING_REPORT.md` "Bottom line 1".
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`, 2026-12-21 04:22–04:29 UTC:
  - user quote at 04:22;
  - probe commands at 04:25–04:28, copied to `code/`;
  - findings in the assistant message at 04:29.
- High confidence for these four decisions; it is a small sample.
