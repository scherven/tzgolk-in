---
id: 2026-12-22-floor-overrule-playouts
title: mtg floor overrules played out (is the floor right when it blocks the net choice?)
area: mtg
kind: audit
status: done
started: 2026-12-22
ended: 2026-12-22 12:40
machine: mac
asked_by: user
recorded: live
related: [2026-12-22-mtg-floor-review-probes, 2026-12-22-mtg-floor-ablation]
---

## Question

The user: "play out both options and investigate". Where the floor strikes the
net's favourite option, or plays another, which of the two wins more? Per rule.

## Setup

`mtg-play overrule` (mtg/ai/src/overrule.rs): net i00080 (+combat=1) vs itself,
human FDN decks, both seats under the floor at HEAD 82cc8f0. At an overrule both
options are played to the end in the same sampled worlds, the plain net (argmax)
choosing for both seats afterwards. Points = 100 x win probability, floor's
option minus the net's. s.e. over games (roots of one game are not independent).
Decks seen by both sides as in training (no deck guessing).

Limits: the judge is this net playing itself; an option it plays badly
afterwards looks worse than it is.

## Decision rule

Set before any playout was run. Per rule, mean difference and s.e.:
- below -2 s.e.: the rule hurts; look at its roots and propose a change.
- above +2 s.e.: it helps; keep it hard.
- within, with s.e. under 1.5 points: no measurable effect.
- else: undecided.
Total effect per game = mean difference x overrules per game.

Second round, written before it was started (2026-12-22, about 11:10): the first
round showed the cancel rule below -2 s.e. (-5.9 +- 1.4) and the card sweep
changed the floor, so the first round was stopped early (planned 1,500 games) and
the changed floor measured instead:
- `floor-overrules-2`: the same playouts on the changed floor, new seed (2),
  1,500 games, every cancel overrule tried. Same rule per floor rule.
- `floor-round2`: full games, net+floor vs the plain net, same seeds (9000 to 9007, blocks of 250) and
  decks for three arms: old floor (82cc8f0), new floor, new floor without the
  cancel rule. 2,000 games each, read as paired differences. New vs old: a loss
  beyond 2 s.e. sends the changes back. Without cancel vs with: beyond 2 s.e.
  either way settles the recommendation; else the playouts decide it.

Third round, written before it was started (about 11:35). The user, on the
result above: remove the cancel rule, and "soften all opinions, we only want
facts if it is actually 100% true". The softened floor strikes only facts (does
nothing, lethal, wins now, sure death with no other way out); everything else
takes 3 off an option's log-odds (unused mana 1), weights read off the playouts
of round one, so a net sure enough overrules it.
- `floor-round2`, arm `soft`: same 2,000 games, against `new-off-cancel` (the
  same rules, hard). Softening is the user's decision and stays either way; a
  loss beyond 2 s.e. is reported as its price, with the weights to look at.
- `floor-overrules-2` restarted from nothing on the softened floor (109 lines of
  the hard one set aside unread but for a count): is each lean still right where
  it changes the net's choice?

Fourth step, not planned beforehand: endless games found in round three were
fixed (arm `final`), then the rule "passing here loses the game" was added and
what counts as certain was tightened (arm `last`: same deals, final code). The
user: "okay yeah add that rule, and make sure that the model ... can train on
any decision point necessary."

## Results

**Full games**, net+floor vs the plain net, points of 100, 2,000 paired deals
per arm (`results/games.txt`):

| arm | what | points |
|---|---|---|
| old | floor at 82cc8f0 | 52.10 |
| new | after the card sweep, all rules hard | 52.65 |
| new-off-cancel | same, no cancel rule | 54.15 |
| soft | opinions as advice | 54.00 |
| final | + loop fix, stricter "does nothing" | 54.05 |
| last | + "loses now", stricter certainty | 54.05 |

Paired: without the cancel rule +1.50 +- 0.51; soft minus hard -0.15 +- 0.51;
final minus old +1.95 +- 0.72; last minus final +0.00 ± 0.00 (paired, 2000 games, 0 differ), so the last rules changed no result.
Last minus old +1.95 ± 0.72 (paired, 2000 games, 210 differ).

**Overrules played out**, points of win chance per overrule:
- Hard floor, 645 games (`results/round1.txt`): the cancel rule -5.61 +- 1.20;
  no other rule below -2 s.e.
- Softened floor, 1,200 games (`results/round3-soft.txt`): no advice hurts.
  Best: keep +15.3 +- 2.7, swing_back +6.9 +- 2.8, land_colour +5.4 +- 1.2,
  harmful +2.5 +- 0.8. All together +8.0 +- 1.8 per game with both seats on it.
- "Loses now", 939 games (`results/loses-now.txt`): 28 overrules, 0.03 a game,
  no gain seen (+0.0). It matters in puzzles (flash a blocker in at 3 life: net
  0/8 before, 8/8 after), rarely in games.
- Of 87 bans by "loses now" and "survive", one banned option won in 2 of 8
  worlds: the net had begun the ability, cancelled it and passed, which is the
  same as passing. No world was survived with it used.

**Endless games.** Without the cancel rule 6 of 2,000 games ran into the
6,000-decision cap (old floor: 2). Cause: "you may cast these for free" windows
come back after a cancel. The cast guard now covers them (e5a6dd7); 0 after.

**What the model is asked** (`mtg-play choices`, 200 to 300 games of the floor
against itself): 84 decisions a game over both seats. Options it could not tell
apart: 5.1% of decisions before (yes or no, modes, cards, targets), 0.1% after
(`answers.rs`; what is left is damage to identical creatures). An option without
an id: 1 to 3 decisions. A tiny random net trained for two updates end to end;
trainer and engine agree on its outputs to 2e-7. The older net plays the same
games as before (win and margin equal in both modes).

**Speed.** The floor in self-play costs 6.5 times: 240 games in 22.5 s against
3.4 s (Mac, 8 threads, other work running). 65% is playing options forward.

## Verdict

By the rule set: the cancel rule hurt and is gone; every other rule helps or has
no measurable effect. Softening costs nothing measurable. The floor is worth
about 4 points to this net at play time. Whether it helps a net that trains on
it is not known; that is arm B in `mtg/MODEL_TRAINING_PLAN.md`.

Limits: one judge net, FDN only, the judge plays both sides of every playout.

## Next

`mtg/MODEL_TRAINING_PLAN.md`, for discussion. Don't bring back a cancel rule.
Make the floor cheaper before a long run.

## Sources

`mtg/data.nosync/runs/floor-round2`, `floor-overrules-2` (stopped by hand at
1,200 of 1,500 games), commits 21cae3b, 0d30044, e5a6dd7, 991f5c7, 24127b5,
ff149f7, 7311d7b. The old and new arms ran on engine 14c2535128, soft, final and last on
67b16c33ba, whatever `phase_commit` in the files says.
