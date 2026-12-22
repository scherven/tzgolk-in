# Training the model: plan for discussion

2026-12-22. "The model" is a new net, from random weights, that trains and plays on the rules floor. The user has agreed to step 2, the small tests (`experiments/2026-12-22-mtg-model-small-tests`). Step 3, the long run, still needs their word.

**The engine changed after this was written.** The model is to train on Antikythera (`aky-play`) as soon as the conditions in `experiments/2026-12-22-mtg-engine-switch` hold, with the same inputs, choices and floor as on phase (`mtg-play`); see [ENGINE_SWITCH.md](ENGINE_SWITCH.md). The arms, the recipe and the rules below stay. Every speed and duration below was measured on phase and has to be measured again: with games this cheap, learning becomes the slow part.

## Recommendation in short

Train by self-play with PPO, win or loss as the only reward, both seats on the floor, starting from nothing. First make the floor cheaper to run, then spend one night on four small paired tests, then do one long run with the settings that won. Search comes after that, first as a player, and as a teacher only if it proves itself.

## What the model trains on

- It is asked at every decision with two or more legal options, about 84 a game over both seats: 37 with priority, 22 attacks and 9 blocks (one creature at a time), 5 targets, and 11 spread over rarer kinds (discards, modes, mulligans, damage splits).
- Options that certainly do nothing, or certainly lose while another may not, are removed. Everything else stays open.
- The floor's advice ("probably keep the mana") is an input on each option. Nothing is taken off the option's score, so the model learns what the advice is worth.
- Every option now says what it is: its cards, yes or no, the mode, the number. Decisions with options the model couldn't tell apart fell from 5.1% to 0.1% (what is left is identical creatures).
- Not the model's to decide: which lands pay for a spell (the engine picks). When two triggers of its own go on the stack, it sees the order but not which trigger is which (0.4 a game).

## What the evidence says

Strength: strong = several independent results or our own large test; moderate = one good source; weak = one small or self-reported source.

| Choice | Evidence | Strength |
|---|---|---|
| PPO self-play, not a fictitious-play or regret method | Over 7,000 runs on five hidden-information games: those methods "fail to outperform generic policy gradient methods" ([2502.08938](https://arxiv.org/abs/2502.08938)). Ataraxos (Stratego, also dou dizhu) and PerfectDou are policy-gradient self-play too. | strong |
| Keep going longer than we did | `play-steps` was stopped at 88 of 750 iterations while still rising: 53.4, 55.4, 57.8% (each ± 2.4) against the last bridge net at iterations 25, 50, 75. | moderate (ours) |
| Separate critic that can't reshape the policy | Ours: 0.664 against the bot, 0.405 to 0.529 with a shared critic, which memorised games. | strong (ours) |
| Critic sees the hidden cards in training | PerfectDou ([2203.16406](https://arxiv.org/abs/2203.16406)). Our Brass test found no difference (0.418 and 0.416). Our critic now gets four numbers about the opponent's hand (cards, lands, total mana cost, creatures), not the cards. The recipe keeps that. | moderate |
| Learn only from the quarter of decisions that mattered most | manabot: training on all rows scored 41.7 ± 3.4% against the top quarter at equal time. | weak to moderate |
| Steadier updates: more games per update, one pass, falling learning rate | Ours: 4.2% of the bridge update was signal. manabot's larger nets lost strength with two or four passes. | moderate |
| Average the weights | Ours: 52.5 ± 1.2% against the unaveraged net. | moderate (ours) |
| No search as a teacher yet | Ours: expert iteration 50.8 ± 0.9%; Brass distillation failed every way tried. manabot: 44.1% (mixed) and 24.2% (pure) against plain self-play at two hours, and no gain again on a mature net. | strong |
| Search as a player, later | Ours: 0.668 against 0.576 (an upper bound: it knew the deck list). manabot: +12 to +17 points. | moderate |
| Start from nothing, not from the old net | From nothing we reach about 0.67 to 0.69 against the bot in 17 minutes on the PC, so a warm start saves little and would carry old habits over. A teacher that fades out gained 6 to 11 points for manabot (exploratory). | moderate |

**Closest earlier work:** [manabot](https://github.com/manabot-community/manabot) trains Magic Limited with this kind of recipe and reports 65.6% against its scripted bot after about 514,000 games. It is young, uses its own small engine, reports its own numbers and mostly has one or two seeds, so I use it for what to test, not as proof. Outside Magic, the nearest are dou dizhu (hidden hands, long lists of legal plays), Stratego, poker and bridge.

**One idea to hold back:** VRPO ([2605.19235](https://arxiv.org/abs/2605.19235)) has the critic judge each action instead of each position, which removes much of the noise and beat PerfectDou. It fits our noise problem, but it is a bigger change; try it if the main run stalls.

## The plan

**Step 1. Prepare (no training).** Done on 2026-12-22, except that the speed is only measured on the Mac: `MTG_FLOOR_QUICK=2` takes about 0.4 of the judging time with the same bans and forced plays (use it for training), `--adv-keep` is the filter, and each log row has `kinds` and `flags`.
- Make the floor cheaper. It slows self-play about 6.5 times on the Mac (about 11 games a second instead of 70, on a busy machine), and 65% of the time goes on playing options forward to see whether they do anything. Aim for 25 or more with the same verdicts.
- Add the "decisions that mattered" filter to the trainer.
- Log per kind of decision: how often it passes, how sure it is, how often it goes against each piece of advice.

**Step 2. One night of small tests.** Two seeds each, equal machine time, 60,000 games for the base arm.

| Arm | Question |
|---|---|
| A. Base | the recipe below |
| B. Base without the floor | does the floor help the model learn, or only play? |
| C. Base + top quarter of decisions | does the filter pay for us? |
| D. Base with 4,000 games an update, one pass | does less noise beat more updates? |

Made with `mtg/tools/model_tests.py make JOB_DIR --engine antikythera --prefix NEW`. The arms train and meet each other in `aky-play`; the matches against phase's AI and the old net are for information and played in `mtg-play`. Its first step checks that both programs read and answer alike. The report names the engine and the share of cut-off games with every result.

Rule, set now: each arm plays A over 2,000 paired deals per seed. Adopt a change if it wins by more than 2 standard errors pooled over seeds and is ahead in both. If B wins, stop and rethink the floor's place in training before the long run.

**Step 3. The long run.** 500,000 games, about 9 hours at 15 games a second. The learning rate falls over the last 40%.

**Step 4. Check it, then add search as a player.** Other sets come after FDN holds.

### Base recipe

PPO, 1,000 games an update, 3 passes, learning rate 3e-4 falling to 3e-5, clip 0.2, GAE 0.85, entropy bonus 0.01, separate detached critic over the last 20 updates, average of the last 50. Net 256 wide, 6 blocks. 80% of games against itself, 20% with one seat an earlier version. These are `play-steps`' settings, apart from the start and the floor.

## How we'll know

- Opponents, always on the same paired deals: phase's AI, the `floor` agent, the old net with the floor (only as a yardstick), and earlier versions of the model.
- Which program: `mtg-play` for phase's AI and the old net (as in all their earlier results), `aky-play` for the rest. The best net also plays its predecessor once in `mtg-play`, as a second opinion on the rules. Win rates from the two programs are never put into one comparison.
- Every 50,000 games: 1,000 deals against each. At the end: 2,000 or more.
- **Worth it:** at least 55% against the old net with the floor, and ahead of phase's AI by more than the old net was (0.54).
- **Stop early:** two checks in a row with less than 1 point gained after the learning rate has fallen, or a warning sign that lasts.
- Warning signs: always or never passing, always attacking, certainty collapsing for one kind of decision, the critic no better than a guess on new games, losing to its own earlier versions, a puzzle it used to solve.
- Puzzles (floor, flash, easy, medium, hard) at every check. They are never trained on.

## Time

On phase. On Antikythera the pilots have to show it first.

| Step | Estimate | From |
|---|---|---|
| Small tests | 9 to 12 hours | 8 runs of 60,000 games at 15 games a second, plus matches |
| Long run | about 9 hours, and 1 to 2 for the checks | the same rate |

15 games a second was the PC with the floor on the older engine. It hasn't been measured on the new engine, so I'd measure first. A faster floor shortens both.

## To decide

1. Start from nothing (my pick), or from a fading teacher?
2. Is the night of small tests worth it, or go straight to the long run with the base recipe? I'd do the tests: B decides whether the floor belongs in training at all.
3. PC, Mac or both?

## Not checked

- The ablation numbers inside the Ataraxos, PerfectDou and VRPO papers: I read the abstracts myself, the details came from a research pass.
- Whether the new inputs help. They only make the options distinguishable; the tests above don't isolate them.
