---
id: 2026-12-22-mtg-floor-combat-advice
title: Four more pieces of combat advice for the floor: free block, free attack, lost attacker, needless chump
area: mtg
kind: test
status: done
started: 2026-12-22 22:05
ended: 2026-12-22 22:10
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
**(a) Old games unchanged**: `bot:floor` against the net, 100 deals (200 games), seed 88: the same scores in every game from the
old program and from the new one with the four switched off.

**(c) as planned is void.** The same 200 games also came out identical with the four switched on. In self-play and the arena the
floor's bot is the heuristic bot with the facts enforced; advice is only an input for nets (`play.rs`, `floor_check`), so no bot
match can judge advice. Replaced, after seeing this, by `code/follow_or_not.py` on the 20,000 no-floor games of
`2026-12-22-mtg-credit-estimators`: where a rule applies, result minus the critic's value before the step (win +2, loss -2),
with the rule against against it (`results/follow_or_not.txt`):

| rule | steps with it | steps against it | with minus against | 2 s.e. |
|---|---|---|---|---|
| free block | 35,227 | 3,325 | +0.41 | 0.04 |
| free attack | 98,142 | 15,230 | +0.32 | 0.03 |
| lost attacker | 39,539 | 6,785 | +0.24 | 0.04 |
| needless chump | 40,760 | 7,756 | +0.36 | 0.04 |
| swing back (existing advice, for scale) | 7,544 | 2,585 | +0.21 | 0.07 |

**(b) How often they fire** (`results/fires.txt`): 600 floor-mode games of the no-floor net `cl-g85-s1` (it has never seen
advice), new program, `MTG_FLOOR_QUICK=2`. Decisions a game with the advice on some option, and how often the net took the
advised-against option: free block 0.95 (5%), free attack 6.26 (5%), lost attacker 1.13 (14%), needless chump 1.27 (18%).
For scale: swing back 0.28, lethal attack 3.86.

## Verdict
**Kept on by default.** (a) holds. The planned bot match could not test advice, so the rule's second half is unmet as written;
the replacement points the same way for all four: going with each rule did better than going against it by 0.24 to 0.41 of the
4-unit win-loss scale, each at least as large as for the existing swing-back advice.

Limits: the replacement is not a controlled test (the net chose, and odd choices may come with odd positions), and its rule
definitions come from the fact bytes, without the Rust rules' exclusions (menace, triggers). Nets trained on the floor before
this commit have never seen these four inputs on; `MTG_FLOOR_OFF=free_block,free_attack,lost_attacker,needless_chump` restores
the old inputs for them.

## Next
- The floor run and the four-arm test will show per reason how often a floor-trained net overrules each.
- Same method for other candidates before writing them (removal on the biggest creature, restrictive lands first).

## Sources
- `mtg/ai/src/floor.rs`, `mtg/ai/src/combat.rs` (this commit); `mtg/data.nosync/lab/advice-check`, `sp-advice-check`.
