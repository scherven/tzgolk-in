---
id: 2026-12-22-mtg-model-small-tests
title: Does the floor help the model learn, and which update suits it (four arms, two seeds)
area: mtg
kind: test
status: stopped
started: 2026-12-22
ended: 2026-12-22
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-floor-responses-speed, 2026-12-22-floor-card-sweep, 2026-12-22-floor-overrule-playouts, 2026-12-21-mtg-play-steps, 2026-12-21-mtg-play-expert]
---

## Question
Step 2 of `mtg/MODEL_TRAINING_PLAN.md`. "The model" is a net from random weights that trains and plays on the rules floor. Before the
long run: does the floor help it learn, or only play? Does learning only from the decisions with the largest advantages pay? Do bigger,
single-pass updates beat more updates? User, 2026-12-22: "yeah run tests, use the pc if you need". The long run itself still needs their word.

## Setup
- Code: `mtg/tools/model_tests.py` (job, plan, report), `selfplay/train/ppo.py` (`--adv-keep`, `kinds` and `flags` in the log: 0125139),
  floor with `MTG_FLOOR_QUICK` (23708d3).
- Job: on the PC, `python mtg/tools/model_tests.py make mtg/data.nosync/runs/model-tests`, then `trainctl.py start model-tests`. Runs `mt-*`.
- Arms, two seeds each, from random weights:
  - A: base recipe on the floor (`--mode 4`). 60 updates of 1,000 games, 3 passes, lr 3e-4 to 3e-5 over the last 40%, clip 0.2, GAE 0.85, entropy
    0.01, detached dense critic (window 20), 20% of games with one past seat.
  - B: the same without the floor (`--mode 1`): no bans and no advice in training.
  - C: A with `--adv-keep 0.25`: only the quarter of decisions with the largest |advantage| steers the policy.
  - D: A with 4,000 games an update and one pass (critic window 5, so the same number of games).
- Equal machine time: pilots of 8 updates (A, B) and 2 (D) measure seconds per 1,000 games; `plan` gives B and D as many updates as fit in A's
  time. C costs what A does. The pilots see early, untrained play, so check the real minutes in `report.json`.
- Learning rate, averaging (last quarter of a run, not the last 50 updates) and past nets are set as shares of a run.
- Decks: human FDN decks (`human/fdn-decks.jsonl`), not the old drafter's.
- Matches, averaged net of the last update, the whole floor (`MTG_FLOOR_QUICK=0`), each deal from both seats:
  - B, C, D against A of the same seed, 2,000 deals. B plays as trained, without the floor.
  - `Bfloor`: B's net put on the floor only to play, against A, 2,000 deals. It tells learning from playing.
  - All four against phase's AI (`bot:phase`, hidden cards resampled) and against the old net i00080 on the floor, 500 deals each.
- Training looks ahead with `MTG_FLOOR_QUICK=1`: same bans and forced plays in 14,000 decisions, 32 hints differ, about 0.6 of the time.

## Decision rule
Set before the start.
- An arm replaces A's setting if it beats A by more than 2 standard errors pooled over the two seeds, and is ahead in both.
- If B wins by that rule, stop and rethink the floor's place in training before any long run.
- `Bfloor`, phase's AI and the old net are for information; they decide nothing alone.
- If an arm's real machine time is more than 25% off A's, say so next to its verdict. If that favours the winner, repeat it before adopting.
- Parity above 1e-3, or an arm that passes always or never, makes that arm invalid until explained.

**Predictions, written before any result (Claude, 2026-12-22; they decide nothing):**
- A beats B clearly, perhaps 60% or more: B must learn land drops and basic combat itself. Fairly confident.
- C: a small gain or no clear difference. D: level or slightly behind, since it makes few updates in a short run. Not confident in either.
- The one to watch is `Bfloor`: if it matches A, the floor helps the net play but not learn.

## Results
Started on the PC on 2026-12-22, about 13:35 (job `model-tests`), reported by the PC's session. Before it, a miniature of the whole job (`mtdry`, 16 games an
update) ran all 38 steps there without an error in about 10 minutes. Its plan, too small to use as a speed: 308 s per 1,000 games for A, 186 for B, 145 for D.

**13:41, the first pilot crashed on its second update:** `thread has overflowed its stack` (Windows code 3221225725). Threads that play games had Rust's default
2 MB stack; the room and the sweeps already asked for 256 MB. On the Mac the same program always overflows with 1 MB, so common positions need close to 2 MB.
The job was stopped, the stack is now 256 MB in `selfplay/src/cli.rs`, `bank.rs` and two tools (120 games with the same seed are identical before and after),
and the job resumes from the update that failed. The miniature was too small to meet such a position.

**Speed on the PC, first update of A:** 1,000 games in 126 s (8 a second, untrained play, 156 decisions a game) and 4 s of learning. That makes one floor arm
about 2.2 hours and the whole job about 20, not the 6 to 10 first estimated.

**After the fix** the pilots ran clean: A 113 s an update, B 24 s. The floor makes games about 4.7 times as slow, so B gets about 280 updates for A's 60.

**About 14:25, stopped again and thrown away (job `model-tests`, runs `mt-*`): the floor's arms lost games to the time limit.** A training game ends as a draw after 5 s of
engine work, and the floor's look-ahead counted as such work. Cut off: 308 of 8,000 games in A's pilot (3.9%), 123 of the first 2,000 or so in A's first run, but 18 of 8,000
in B's pilot (0.2%). The long games were missing from one side of the comparison only. Only A's first run had begun; no match had been played.
- The floor's thinking no longer counts as engine work and has its own limit of 60 s. On the busy Mac: 0 of 600 games cut off, and the same games come out every time.
- The look-ahead is cheaper as well (`MTG_FLOOR_QUICK=2`, see 2026-12-22-mtg-floor-responses-speed).
- Earlier matches with floor seats on a busy computer can hold such draws too.

**New job: `model-tests-2`, runs `mu-*`,** the same arms, sizes and rule. Pilots are measured again. Two changes, made before any result:
- Training and all matches use `MTG_FLOOR_QUICK=2` (none of 36,000 decisions had a different ban or forced play; 0.5% had different hints).
- `report` shows the share of games cut off. An arm with more than 1% cut off is invalid until explained.

The first plan, now void: 117 s per 1,000 games for A, 24 for B, 106 for D.

**About 14:35, restarted once more, during the first pilot (job `model-tests-3`, runs `mv-*`).** `model-tests-2` cut off only 9 and 4 of its first 2,000 games, but an update still took
128 to 130 s: about 80 s with all threads busy, then 40 to 50 s waiting for one or two endless games to use up their 60 s of thinking.
- The user: "I don't see any reason for letting games go long. Like just cut them off at a second or five seconds or something." The floor's thinking now has a limit of 5 s per game, next to
  the engine's 5 s (`MTG_MAX_THINKING_SECS`).
- So more games with the floor end as draws again than without it. That is now intended; `report` shows each arm's share, and it is stated next to every verdict. The 1% rule above no longer
  holds. If the share stays above 5% after the first few updates, look at which games they are.
- With the whole look-ahead (`MTG_FLOOR_QUICK=0`), 2 of 120 games were cut off at 5 s on the busy Mac, none at level 2. Other tests that use the whole look-ahead can set
  `MTG_MAX_THINKING_SECS` higher.
- `model-tests-2` has no results: it stopped in its first pilot.

Seen in a two-update smoke test (60 games): parity 5e-7; the kept quarter holds 32 to 35% of attack and block decisions, 22% of priority decisions and
2% of mulligan decisions. Arm C may therefore learn mulligans slowly.

**About 14:45, `model-tests-3` stopped by the user, in its first pilot.** User, about 14:45, to the PC's session: "Stop everything queued and download it, i think we're going to switch off phase anyway".
Four of the 8 pilot updates were done: 77 to 88 s per 1,000 games (113 to 128 before), 1.5 to 3.2% of games cut off in the first three. No arm had started and no match was played.

## Verdict
No answer: whether the floor helps the model learn, and which update suits it, is still open. The questions don't depend on the engine.


## Next
Nothing runs until the user decides on the engine. On phase: `model-tests-3` can go on where it stopped. On another engine: the same arms and rule, once the floor is there.

## Sources

