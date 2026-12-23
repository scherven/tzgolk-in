---
id: 2026-12-22-mtg-floor-combat-advice
title: Four more pieces of combat advice for the floor: free block, free attack, lost attacker, needless chump
area: mtg
kind: test
status: running
started: 2026-12-22 22:05
ended: 
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-floor-open-measures, 2026-12-22-mtg-rules-floor]
---

## Question
`2026-12-22-mtg-floor-open-measures` counted four combat situations where a no-floor net often goes against the plain numbers
(0.17 to 0.97 times a game). The user, 2026-12-22: "yeah those can be advice". Written as advice, do they fire about as often as
counted, leave everything else as it was, and does the floor's own bot play no worse with them?

## Setup
- Code: `mtg/ai/src/floor.rs` (`Why::FreeBlock`, `FreeAttack`, `LostAttacker`, `NeedlessChump`, in `combat_step`) and four
  helpers in `combat.rs`. Advice only, never a ban. Rules, per step:
  - free block: some block leaves this creature alive (single blocker enough): lean against not blocking.
  - free attack: none of their creatures can block this one and the counter-attack is no worse for it: lean against staying.
  - lost attacker: every possible blocker kills it, none of them dies, the attack isn't surely lethal, it has no trigger, and
    they have at least as many possible blockers for it as attackers declared: lean against attacking.
  - needless chump: the blocker dies, the attacker lives, and not blocking would leave 10 life or more: lean against the block.
  New reasons are added after the old ones: the inputs' positions and the spec's sizes don't change. Nets trained on the floor
  before this have never seen these four inputs on.
- Checks: (a) with `MTG_FLOOR_OFF=free_block,free_attack,lost_attacker,needless_chump` the new program plays the same games as
  the old one (`bot:floor` against a net, 100 deals, same seed); (b) how often each fires, from 2,000 deals of `bot:floor`;
  (c) `bot:floor` against the net `cl-g85-s1` (steps mode), 2,000 deals, with the four on and off, same seed.

## Decision rule
Set before the build. Keep the four on by default if (a) holds and in (c) the bot with them is not behind the bot without by
more than 2 standard errors of the difference. A rule that alone looks harmful in the counts gets its own on/off match.

## Results

## Verdict

## Next

## Sources
