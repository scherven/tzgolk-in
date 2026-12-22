# Training lessons for game AIs

Lessons from building self-play agents in this repo that apply to any game.
Read this before setting up training for a new game.

## Value target: win or score? Pick one. Never blend them.

**Rule: the value head trains on exactly one quantity. Never mix win/loss with
score (no `a·win + b·f(score)`).**

### What went wrong (Wingspan, 2026-12)

- Our nets trained on `0.7·win + 0.3·softmax(score/8)`.
- An outside self-play net trained on the final point margin. It beat our best
  net by about 19 points per game, at the same sort of search budget.
- The blend is neither a calibrated win probability nor a score estimate:
  - The win part says nothing about how good a win or loss was. A 1-point win
    and a 30-point win get the same target.
  - The score part is squashed by a softmax, so it stops changing past about
    20 points. That throws away exactly the information that tells a strong
    engine from a weak one.
  - The two parts pull in different directions near close games, and the net
    learns a muddle of both.
- Side effect: our net's score predictions were stuck at the levels of its own
  games. It predicted the stronger player's final score 24–37 points too low.

### When to use score (margin)

Use it when **the winner is whoever has the most points**. This covers most
2-player euro games: Wingspan, Tzolk'in, Agricola, Terraforming Mars.

- Target: final margin, own score minus opponent score.
- Scale it by a fixed constant, about the typical spread of margins (say /20).
- Don't squash it with tanh, softmax or a clip that flattens out inside the
  normal range of results.
- Why it's the right default:
  - In 2-player, you win exactly when the margin is above 0. So maximising
    expected margin is very close to maximising wins.
  - Margin gives a graded signal from every game, while win/loss gives one bit.
    That matters most early in training, when nearly every game is a lopsided
    loss or win and win/loss teaches almost nothing.
- Expect a slight tendency to run up the score instead of protecting a narrow
  lead. That costs little in point-scoring games and is outweighed by the
  better signal.

### When to use win/loss

Use it only when:

- **The game has no meaningful score**: chess, Go, Hive, most abstract games.
- **Score does not decide the winner**: sudden-death conditions, a victory
  track separate from points, or tiebreaks that matter a lot.
- **Risk posture is the point**: the agent is already strong, most games are
  close, and it needs to learn to gamble when behind and play safe when ahead.
  Even then, switch the target outright (for example, fine-tune a
  margin-trained net on win/loss). Don't blend.

### Multiplayer (3+ players)

Winning is about rank, not your own raw score, so neither plain target is
quite right.

- Default: a per-seat value vector of each player's score minus the best
  opponent's score (or minus the mean of the others), scaled by a constant.
- If rank is what matters (tournament points), use a per-seat rank utility
  instead.
- Either way, it is still one quantity per seat, not a blend.

### Auxiliary heads are fine

- It is fine to predict win probability, final scores and so on as extra
  heads, to help the network learn useful features.
- Search and move choice use one value only, and that value is the target
  chosen above.
- If you want a win probability for display, read it from an auxiliary head
  instead of folding it into the value target.

## Where to look when an agent plateaus

- **Find which part of the game loses the points.** Hand over control to a
  stronger reference player for some rounds or decision kinds, and measure the
  margin change.
  - In Wingspan, round 1 plus setup accounted for about half of an 18.7-point
    gap. Each later round cost about 3 points.
  - Fixes aimed at the whole game (planning, more search) did not reach the
    opening.
- **Probes that sample single decisions spread over the game miss this.** The
  damage from a bad opening shows up later, in how the engine pays off.
- **Use a strong outside net as a benchmark and diagnostic only.** If the
  project is pure self-play, its games never become training data.

## Order of investigation: objective first

What decides how strong a self-play agent gets, most leverage first:

1. **Objective**: what the value head is trained on (see above).
2. **Data**: bootstrap agent, exploration, who the opponents are.
3. **Search**: sims, playout policy, PUCT.
4. **Net**: size, architecture.
5. **Optimiser**: LR, weight decay, steps, batch, window.

Check them in that order. In Wingspan we tuned 5, 4 and 3 for days, then 2,
and found the problem at 1 with a one-line change (`wingspan/RETROSPECTIVE.md`).

## Before the first long run (half a day, saves days)

- **Start with the simplest configuration**: 2 players, base game. Add
  players and expansions only once that trains well.
- **Audit the value target** on bootstrap games: histogram of final margins,
  and what fraction of targets sit where any squashing has flattened. If most
  of the target is the win bit, the net cannot learn "lose by less".
- **Profile the bootstrap agent's style** (action mix, what it builds, how
  it scores). Rollout evaluators undervalue delayed payoffs, and self-play
  keeps whatever style generation 0 starts with.
- **Ask which early decisions pay off only later** (engines, openings,
  set collection). Build the per-round handover measurement (below) before
  the first run, not after the plateau.
- **Pick a progress metric that cannot saturate**: margin with a CI, against
  fixed anchors that are strong enough. Win share against a weak search agent
  hits 1.0 within a few generations and then says nothing.
- **Write down an absolute sanity number** from outside knowledge, such as
  typical scores of good human players.

## Investigating a plateau without a reference player

Stop generating games when the non-saturating metric is flat for three
generations. Diagnose on the existing net and replay instead; each check
below takes an hour or less. A new run costs about a day to say anything.

1. **Are accepted generations real?** Head-to-head of the best net against
   generations 1 and N/2, by margin. The gate can accept noise.
2. **Search amplification gap.** Margin of the net at 10× sims against the
   net at normal sims. Large gap: the policy lags its search, keep training
   or raise sims. Small gap while you are still far from the sanity number:
   the value head misjudges positions. Look at the target and the data.
3. **Value calibration off-policy.** Predicted vs realised margin on games
   played by other agents: heuristic bots, high-sim search, forced
   strategies. Heads that only know self-play levels mean the target or the
   data is too narrow.
4. **Handover by round.** Let a stronger agent (the net with 10× sims, or a
   later generation) play our seat for round 1, rounds 1–2, and so on, and
   the reverse. The margin change per round says where the points are lost.
   Then split the worst round by decision kind. If no single kind explains
   it, the loss is a coherent plan, not a bad decision.
5. **Strategy forcing.** Commit one seat to a scripted opening or strategy
   and let the net finish the game, paired seeds. If a forced strategy beats
   the net's own choice, the net is in a basin. If the net then still values
   its own choice higher, the problem is the value signal, not exploration.
6. **Cross-play independent runs.** Runs from different bootstraps or
   targets, played against each other. Different styles with different
   strength is the evidence for basins; it replaces a reference player.
7. **Offline A/B before a new run.** Retrain on the existing replay with one
   change (target, size, window) and play against the original. This answers
   most net and target questions without generating a single game.

Only start a new run when one of these names a cause, and change that one
thing.

## Search-guided training: check the target is sharper than the prior

Brass, 2026-12 (`brass/`, run `search1`). Started from the 2-player PPO net,
the setup was Gumbel root search with 16 sims and k = 4, 10 turns of lookahead
per sim, and cross-entropy to the improved policy.

**What went wrong.** The net got steadily worse against its own starting
point:

| iteration | 3 | 9 | 15 | 24 |
|---|---|---|---|---|
| margin (VP) | −1.0 | −0.6 | −5.4 | −8.8 ± 1.3 |

Over the same run:
- policy entropy rose from 0.54 to 1.38;
- KL(target‖policy) rose from 0.66 to 0.94, so the net was not fitting its
  targets;
- self-play scores fell from 174 to 150.

Search on top of the trained net then lost to the untrained net (−4 VP),
while the same search on the starting net won by +15.

**Why.** The improved policy is softmax(prior + σ(q)).
- With 16 sims each candidate's q averages about 4 noisy rollouts of a
  stochastic game, roughly ±5 VP.
- At our scale (σ ≈ 1.1 logits per VP), that is ±5 logits, more than the
  real gaps between the top candidates.
- On a confident prior the noise is lopsided: a low q takes most of the
  probability off the top move, a high q adds little. The net fits the
  average of that noise, a flat mix of the top moves.
- No entropy bonus was involved; the targets themselves were flatter than
  the prior.

**Rules:**
- **Measure target entropy vs prior entropy on the first iteration's rows.**
  If the targets are flatter on average, the search signal is mostly noise.
  Stop and fix the search before training on it.
- **Divide σ by the noise in q, not just the score scale.** Use enough sims
  per candidate that the standard error of q is well below the real
  differences, or shrink σ.
- **A play-time gain does not mean the targets are good.** Here search gained
  +6 VP at play time against a different net. Choosing the argmax of a noisy
  q helps; learning the full noisy distribution hurts.
- **Measure search gain against a different net.** Against its own raw net
  it reads +15; against an independent net, +6.
- **A weak value head limits everything built on it.** Here explained
  variance was 0.3–0.4, with an error of about 10 VP. Improve the value
  before relying on search, and use search depth rather than more sims to
  get around it.

## Infrastructure lessons (Brass, 2026-12)

- **Run every periodic job once at iteration 0.** An eval crashed on
  iterations 3, 6 and 9 because the opponent's path ended up in a filename.
  Automatic retries hid it until the run was one crash from giving up.
- **Rotate seats and use paired deals in every evaluation.** Without them,
  results from a few hundred games are too noisy to compare.
- **Check an outside benchmark through a bridge before trusting it.** The
  BrassZero bridge does this by playing their engine and ours in lockstep,
  matching every move by its effect. The same lockstep found three rules
  differences:
  - a mandatory Gloucester bonus;
  - £0 tiles in shortfalls, now adopted as our ruling 13;
  - the order in which shortfalls are settled, which is harmless.

## Proxies, stopping rules and one yardstick (MTG, 2026-12)

What happened: search drafting spent days optimising a deck scorer fitted to
17Lands human games, and its decks then lost real games (0.42–0.49 against
the heuristic drafter's, under every judge). A 1,000-iteration play run
(fdn-play-gena) stopped improving against its own past net around iteration
300 and kept going. Runs were compared on their own "vs bot" evals, which
used different setups, so they could not be ranked until a 15-minute ladder
did it.

- **Validate a proxy against real outcomes before optimising it.** The deck
  scorer's per-deck correlation with real win rate was 0.05–0.14 and it was
  about 3× overconfident (+0.5 score difference predicted 62%, real 55%).
  That was an hour's check. Set the bar (correlation, calibration) before
  any search or training uses the proxy as a target, and expect an
  optimiser to find where it is wrong (here: Elves, nonbasic lands, fewer
  creatures).
- **Every long run has a stopping rule in its config.** For example: stop or
  switch when the win rate against a past net stays within its CI of 0.5 for
  three evals in a row. Decide it before the run, not while watching it.
- **One shared yardstick.** Rank every finished run, and long runs every 100
  iterations, on the same ladder (fixed anchors, paired deals, both seats).
  Per-run evals with their own setups cannot be compared with each other.
- **What a "good deck" is depends on who plays it.** The heuristic drafter's
  creature piles won 65% when the bot played them and 51% when the best net
  did. Label draft and build quality with the strongest play net, and treat
  those labels as stale once that net improves. Draft, build and play
  cannot be optimised as independent layers.
- **Check an analysis on a known case before reading it.** "Our games are
  shorter than 17Lands'" was a sampling bug: the first 48 games of a log are
  the shortest ones, because logs are written as games finish.
- **Prefer short experiments that end in a decision.** Write down, before
  running, which result would change the next step. A 15-minute ladder and a
  3-hour judge check answered more than multi-day runs did.

## Before trusting a run: options, feedback, noise (MTG bridge run, 2026-12-21)

What happened: a two-day run that trained draft, build and play for Magic
ended with a play net 2.5 points weaker than the average of its own last
nets. It had learned a cut-down game (attack with nobody, one creature or
everybody), on decks that never changed although the drafter did. None of
this showed in the run's own curves.

- **Check that the offered moves cover the game's legal moves, before
  training.** The engine's list for its AI held "attack with nobody, with one,
  or with everybody" and at most one blocker. Its own planner used something
  else in 67% of games. The net learned to attack with everybody 82% of the
  time; asked one creature at a time, the same net does so in 32%.
  - How: record a full-strength player's (or a human's) moves, and count how
    often the chosen move is not on the list the agent gets.
  - Then count the moves the agent cannot tell apart: same inputs, different
    result. Here, 30% of the blocks.
- **Prove that every feedback path carries something.** The play run read a
  deck file that a side job should have refreshed and never did: 1,966
  iterations on the first day's decks.
  - Log a hash of every input file in each iteration's line. Stop the run if
    a file that should change has not.
- **Measure one update on games it did not train on.** An update of 1,000
  games and three passes gained 38 points on its own games and −0.2 ±0.2 on
  others. 4% of such a gradient was signal. The curve looked like a plateau;
  it was a cloud of steps around a better centre.
  - Keep a running average of the weights and deploy that (+2.5 ±1.2).
  - "Heat" = learning rate × passes / √(minibatch) is one knob. Let it fall
    once the averaged net stops gaining, not before.
- **Use "the same net, only less random" as a control** for every claim that
  an update or a new input helps. Sampled play is worth 3.4 points less than
  the net's top move, so much of what looks like learning is only sharpening,
  and a player that takes its top move gets nothing from it.
- **A refitted reward promises more than it gives.** Each refit of the deck
  scorer on 150,000 games promised +1.4 to +3.6 points and delivered 0, twice
  a loss: the drafter fits the scorer's luck.
  - Judge with a second scorer fitted on other games, put 500,000 games
    behind the one you train on, and go back to the accepted weights after a
    rejection.
- **Look for free labels first.** The play run's own training games gave as
  good a deck scorer as 12.6 hours of games played for the purpose.
- **Deterministic players repeat themselves.** Two players that always take
  their top move play the same game twice from the same deal: half of the
  gate and label games were exact copies. Count distinct games.
- **Ask what the search is told.** Our search dealt the opponent's hidden
  cards from their real decklist, because the library function for it does.
  No player of a draft game knows that list, so every gain measured that way
  is an upper bound. Test it: how much of the hidden state do the imagined
  games get right? (100% with the list, 42% with a guess from the cards seen.)
- **A fixed opponent must not depend on the clock.** phase's AI stops thinking
  after 1.5 seconds, so it is weaker on a busy computer. Give it a limit it
  never reaches, and check what else hangs on that limit: with none at all it
  also turns on a lookahead that it never uses otherwise.
- **Before an engine or data file is replaced, copy what a running experiment
  reads.** A queue loads its files again at every step.
- **Write units next to numbers.** 0.024 nats was reported as "2.4 points"
  (it is a typical edge of 11), and a win was counted as a margin of 1 where
  the arena counts 2, which doubled every gain. Test each analysis script on
  a case with a known answer.
