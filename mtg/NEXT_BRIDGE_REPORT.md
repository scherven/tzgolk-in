# After the bridge run: what to speed up, what to change, what to run next

2026-12-21. **Draft: parts marked (running) wait for results.** Details are in `mtg/research/bridge2/` (01 to 07) and in `experiments/`.
± and [ ] are 95% intervals. A "point" is one percentage point of win rate.

## Short answers

| You asked | Answer |
|---|---|
| Can it go faster? | Yes. A quarter of the CPU per game is already gone. A faster rules engine is built and being checked (running). |
| What worked in the bridge run? | The first 6 hours of play training (+70 Elo) and the first 3 hours of draft training (66% against the start drafter). |
| What didn't? | Almost everything after that. The draft loop took 22 more hours and gained nothing. |
| Is it smart to train all three together? | Let them use each other's newest decks and games, yes. Make them wait for each other in a loop, no. |
| How do we keep the feedback flowing? | Use the play run's own games as the feedback for everything. They are free, and as good as the games we played for labels. |
| How extensible is it? | The engine runs 172 of 179 sets today. One net for all sets is possible, after about half a day of repairs. |
| Bigger nets? | No. Ten times the weights bought almost nothing. |
| More training? | Yes, but calmer, with averaged weights, and with the full game to play. |
| A paradigm shift? | No. The method is fine. The game we trained on was cut down, and our updates were mostly noise. |
| Are we short of compute? | Not yet. Wait with renting until a method climbs and still needs more than two days on the PC. |

## The biggest find: our agents play cut-down Magic

The engine's list of moves for its AI holds only three kinds of attack: nobody, one creature, or everybody. It also holds at most one blocker per
combat. Our nets and our heuristic bot pick from that list. phase's own AI does not: it plans combat itself.

- phase uses an attack or block that our agents can't make in **67% of its games**.
- Our final play net attacks with everybody **82%** of the time when three or more creatures could attack. The heuristic bot does so in 49%.
- Asked creature by creature, the same net attacks with everybody in only 32%. So the habit came from the list, not from the net.

**What this changes:** every result so far, including the bridge run's, is about that smaller game. Card values are probably off too: wide boards
too high, big blockers too low.

**What I did:** agents can now declare attacks and blocks one creature at a time, so every legal combat is possible. They also see what each
fight would do (who dies, how much damage is stopped). A new play run, `play-steps`, trains with this (running).

The audit made on the PC tonight points the same way. The biggest mistake it saw in our nets was attacking into a deadly counterattack. The new
inputs say, for every attack, how much the counterattack does at least and whether it kills.

## Speed

| Change | Effect | State |
|---|---|---|
| Our self-play code | a quarter less CPU per decision (a fixed test fell from 60.5 to 41.8 seconds) | in use |
| Rules engine, ten changes | a guess from the profile: 35 to 45% less CPU per game | (running) built and being checked for identical games |
| Cards kept from one game to the next | about 5% (a guess) | (running) |
| Search that looks four turns ahead instead of playing to the end | several times cheaper per playout, and less noisy | (running) |
| No separate label games | saves 82 of the 250 minutes of a draft cycle | ready, see "Feedback" |
| Draft passes of 150 iterations instead of 400 | saves about 40 minutes a cycle | for the next run |
| No game played twice | the last run lost 7.7 hours to exact copies in its label and gate games | for the next run |
| Training counts its evaluations toward its thread limit | the Mac no longer runs over 14 threads | in use |
| Fewer spells started and taken back | the net takes back 1 in 10 spells and 1 in 3 abilities, mostly as soon as it sees the targets. That costs 7% of all decisions | an idea, not built |

Where the time goes: 41% is listing legal moves and 42% is applying them. The net takes about 7%. So the rules engine is the place to save.

## What worked and what didn't

| Step of the bridge run | Hours | What it bought |
|---|---|---|
| Play training, first 600 iterations | 6.3 | **+70 Elo** [56, 81] |
| Play training, next 1,366 iterations | 11.4 | +27 Elo |
| Draft training, first cycle | 3.3 | **beats the start drafter in 66% of games** |
| Draft training, cycles 1 to 8 | 8.2 | nothing: 49.96% ±0.6 per cycle |
| Label games for the deck scorer | 12.6 | nothing we couldn't have had for free |

The last three findings explain why it stopped:

- **Play training was mostly noise by then.** One update improves results on its own 1,000 games by 38 points, and on other games by −0.2 ±0.2.
  The average of the last 91 nets beats the final net by **2.5 points ±1.2**, for free.
- **The drafter learned the scorer's mistakes.** After each refit the scorer promised +1.4 to +3.6 points. The games showed none, and twice a loss.
- **Play never saw the new decks.** The file it read was never updated, in 1,966 iterations. Nothing in the logs said so.

## Together or in stages?

**Share everything, but don't wait for each other.**

- Draft and play gains simply add up. In the same rooms, the better drafter is worth 14 points with the old play net and 13.4 with the new one.
- Which decks are good hardly depends on which of our nets plays them (correlation 0.97 between the first and the last). So a drafter doesn't
  need a new scorer every two hours. It needs one after a big step in play, about 50 Elo, or after a change of the rules, like full combat.
- Paying the drafter with real games instead of the scorer would not work. Decks from the same packs differ by a few points, and one game is a coin
  flip. Per second of CPU, the scorer says 3,000 times more about a draft than a real game does. Games are worth far more inside the scorer.
- There isn't much left in the draft either. Even a perfect reward would take today's 0.72 against heuristic decks to about 0.76.
- The one controlled test I found in the literature favours joint training (81% against 68%, in a much simpler card game with 760 times our data).
  So one shared net for all three is worth a test later, not now.
- This was measured between nets that all play the cut-down game. Full combat may change it, so the plan below checks it again.

## Feedback between the parts

| Path | In the last run | Next run |
|---|---|---|
| Play → scorer | separate label games, 82 minutes a cycle | the play run's own training games. A scorer fitted on them predicts as well as the best one of the last run |
| Scorer → drafter | refits on 150,000 games; the drafter chased their luck | 500,000 games behind every refit, and a second scorer fitted on other games as the judge |
| Drafter → play | broken: the deck file never changed | half of the decks from the newest drafter, half ordinary. The trainer now logs a fingerprint of the file in every iteration, and can stop when the file goes stale (`--fresh`) |
| Gate → drafter | a rejected drafter stayed in training | go back to the accepted one |
| Real games → builder | never measured | (running) the scorer's builder against the room's builder. The scorer expects 58 to 60% for its own |
| Search → play | the net copies the search's choices (`play-expert`): 51.4% ±2.1 against its start after 12 rounds, when you stopped it | use the search when playing for real, not as a teacher. Eight other groups tried copying it; none kept a gain |

## How extensible is it?

- **The engine is ready.** 172 of 179 sets load. 14,400 games on Duskmourn and Khans finished without one getting stuck. The Pauper Cube loads
  too (440 of 450 cards), and all of the power nine work.
- **Play carries over in part.** The final net was trained on Foundations only. On Duskmourn it still wins 0.669 ±0.029 against the heuristic bot
  (0.771 at home). Most of that is general play, not card knowledge.
- **Drafting and card values don't carry over,** but they are cheap: about an hour per set.
- **What ties a net to one set** is its list of cards. The way out is one list for all training sets, the rules text of every card, and games of
  several sets in every iteration. The tools for that exist (`multi_set.py`, `net_to_set.py`).
- **Fix first, about half a day:** the text part of our nets dies in training (2 of 256 units are left), two-part card names are unknown to the
  play net, and a net for one set loads into a run for another without a warning.
- Human data isn't needed. The net trained on human picks was no better a start than the heuristic drafter (0.670 against 0.666).

## Bigger nets, more training, or something else?

- **Bigger nets: no.** With the same games, a value net with ten times the weights explains 0.1 to 0.5 points more of the results. Twice the games
  give 1.5 points. Strong card-game nets elsewhere have 0.7 to 20 million weights. Ours has 5 million.
- **Better inputs: yes.** Telling the net what a fight will do gives 1.57 [1.28, 1.83] points a game on blocks, against 0.26 with what it saw before.
  That is now in the net's inputs.
- **More training: yes, but calmer.** Our updates are 9 to 48 times hotter per decision than those of three strong runs. The new run keeps a running
  average, and lowers its learning rate once the average stops gaining.
- **More data later.** The closest published match needed 1.3 to 2.1 billion decisions. Our run had 0.17 billion.
- **Search while playing: promising, but we measured it too kindly.** It gained about 9 points, but it knew the opponent's exact 40 cards. A real
  player doesn't. A fair version, which guesses the deck from the cards seen so far, is written and waits for its test (running).
- **A paradigm shift: no.** Plain self-play like ours took others to the top in similar games. What we lacked was the full game, calm updates
  and good inputs.

## Compute

- **Don't rent or buy yet.** 100 rounds of the search-guided run take 67 hours on the PC, or about 10 hours and $23 to $36 on a rented machine.
- **Rent when** a method is climbing, the PC would need more than two days, and the next decision waits for it. A pilot costs under $5.
- **Before that, use what we have.** The PC had no training job for 26 hours after the last run.
- **The Mac runs out of memory, not cores.** Compiling the rules engine takes 10 to 14 GB and pushed it deep into swap tonight. Compiling and
  training belong on the PC.

## The next run

Same three parts, in stages. Each stage starts when the one before it has earned it, not by the clock.

| Stage | What | Goes on if | Stops if |
|---|---|---|---|
| 1. Play, full combat | `play-steps`, from the old final net. Hot until the running average stops gaining, then cool to a tenth of the learning rate (running) | the average beats the old net with 55% or more over 2,000 deals, and is no worse against phase's AI | below 52%: full combat doesn't pay in training, keep the old net |
| 2. What are cards worth now? | replay the 6,400 test decks with the new net (48,000 games), and fit a scorer on stage 1's own 700,000 games, in two halves | always | deck strengths agree 0.9 or better with the old ones: keep the old drafter, skip stage 3 |
| 3. Draft | 150 iterations on half A of the scorer, judged by half B, then one gate of 16,000 games, all different | the gate shows a gain of 1 point or more | below that: go back to the old drafter and spend the time on play |
| 4. Play on the new decks | half new decks, half ordinary ones, with the deck file's fingerprint in the log | 10 Elo or more in 4 hours | less than that twice in a row |
| 5. Round again from 2 | only after 50 Elo of play, or a rule change | | |
| Every stage | phase's AI and the heuristic as fixed opponents, plus Duskmourn with no extra training | | |

What it needs from the PC: stages 1 and 4 at about 40 games a second, 7 hours per million games before the engine speedup.
