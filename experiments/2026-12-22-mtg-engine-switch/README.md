---
id: 2026-12-22-mtg-engine-switch
title: Moving the player from phase to the Antikythera engine
area: mtg
kind: test
status: running
started: 2026-12-22
ended: 
machine: mac, pc
asked_by: user
recorded: live
related: [2026-12-22-infra-antikythera-test, 2026-12-22-infra-fast-engine-survey, 2026-12-22-infra-compact-fdn-engine, 2026-12-22-mtg-model-small-tests]
---

## Question
User, 2026-12-22: "the switch can run into the holidays, as long as you're still able to start training when it finishes. Okay yes start the switch, use agents as needed. Pause anything that's running except tests that
everything still works. Make sure everything is perfect." Can the model train on Antikythera with the same inputs, the same floor and the same rules as on phase, and how much faster is that?


## Setup
- Antikythera 55367f25, our branch `tzgolk/base` in `mtg/antikythera.nosync` (not in this repository, like phase). Our layer: `mtg/aky`.
- **The net sees and does exactly the same as on phase**: same observation bytes, same action ids, same option features. So a net trained on the new engine can be tested in phase, against phase's AI, the old net and the
  puzzles there. phase stays as it is, as the second opinion on rules and as the way back.
- Rules: every FDN card read against its text; positions with random boards played out in both engines (the harness of `infra-antikythera-test`, extended).
- Work by agents, each part checked by another that didn't write it.


## Decision rule
Set before any result. Training starts on the new engine only when all of these hold:
1. **Rules:** in the comparison on random FDN boards, no difference is left that is Antikythera's fault, except ones listed by name with their harm; two rounds in a row with new seeds find nothing new.
2. **Inputs:** in positions set up the same in both engines, every input byte, action id and option feature is the same, or the difference is listed with its reason.
3. **Floor:** the puzzles score at least what they score on phase (floor 31/31, flash 4/4, easy 20/20, medium 16/20, hard 16/20, open 6/6), and in the same positions the bans and forced plays are the same or explained.
4. **Whole games:** the same agents against each other give the same win rates in both engines within 2 standard errors (floor against random, old net against floor), and game length, mulligans, attacks and blocks are alike.
5. **Sound training:** no crash, stuck or endless game in 100,000 games; under 1% cut off; replay from (deal, actions) exact; parity between the player's net and the trainer's below 1e-3; Mac and PC play the same games.
6. **It learns:** a short trial beats its own start, and its net keeps its strength when it plays in phase.


When they hold, the small tests (`2026-12-22-mtg-model-small-tests`, arms and rule unchanged) start on the new engine. The long run doesn't: the user, 2026-12-22: "ask me before the long run".

## Results
Started 2026-12-22, about 15:00.


## Verdict


## Next


## Sources

