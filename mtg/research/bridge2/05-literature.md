# 05. What others do that we don't

2026-12-21. Web research. I ran no experiments; numbers about our own runs are read from their logs.

- "Points" = percentage points of win rate. B = billion decisions (one decision = one call of the net). KL = how far one update moves the policy.
- Our bridge play run = 1,966,000 games = 0.17B decisions. "c08" = its final net.
- Brackets after a number are 95% intervals unless I say otherwise.

## Answer

1. **Nothing I read points to a paradigm shift. Our PPO recipe is the outlier, not the method.**
   The closest published match is [AlphaDefect](https://arxiv.org/abs/2611.31076) (Slay the Spire 2, Nov 2026). One net picks the cards *and* plays the fights, luck is heavy, and the main reward comes late.
   Plain PPO took it from zero to 62–77% wins at the top difficulty (uploaded human runs: 11–20%).
   Five of its six characters needed 2.2–3.5 days and 1.3–2.1B decisions each, on one gaming GPU and 32 CPU threads (one also used a second machine). The first, used to develop the method, took 10.9 days and 6.7B.
   We used 0.17B. At our PC's current speed, 1.3–2.1B is 4.5–7.3 days.
2. **Our plateau has a likely cause and a cheap test.** Our updates look too big for how noisy they are.
   - Our policy still moved KL 0.0204 ±0.0003 per update in the last 100 updates, against 0.0234 ±0.0005 in the first 100. It kept moving after it stopped improving.
   - Per decision, our steps are roughly 9–48 times "hotter" than three successful 2026 card-game runs (table in section 2).
   - [Beukman et al. 2026](https://arxiv.org/abs/2603.06009) show that this makes PPO thrash around instead of improving, and that calmer updates restart learning. Their tasks were robotics and physics, not card games.
3. **Train the three parts on the same games, but not as one undivided policy.** What worked: one shared card encoder, with separate heads, separate credit and separate settings per part, all paid by what happens in real games. Only one success (JueWu) judged its draft with a learned win predictor like our scorer, and it fitted that on 30M matches. We had about 1M.
4. **Stop copying search into the net.** Eight other groups tried it in similar games. None kept a gain. (Two others did gain, both starting from a weak player.) Search at play time is different: it gave several of them +2 to +6, and us +8.
5. **Our inputs are thin exactly where others measured gains:** what each action will do, what the opponent may hold, and what the critic may see.
6. **Bigger nets are not the lever.** Strong card-game nets have 0.7–20M parameters. Ours has 5M.

## What strong systems share, and we don't

| Common practice | Who (of those I read) | Us |
|---|---|---|
| 131K–262K decisions per update, 1–2 passes, learning rate around 1e-4 | AlphaDefect, Luca, palsystem | 86K, 3 passes, 3e-4 |
| The learning rate falls over time | AlphaDefect, Dipam, Ataraxos, Generals | Fixed. The flags exist but were never used |
| Play the running average of the weights | At least 6 | The last weights. `ppo.py` has no averaging |
| The critic sees hidden cards in training | At least 5 | Four counts about the opponent's hand |
| The engine tells the net what each action does | At least 4 | Attack = number of attackers and total power. No blocks, deaths or lethal |
| Extra prediction targets | At least 5 | None. The hook in `play.rs` is empty |
| A transformer over cards and options | Nearly all | An MLP over bags of cards |
| No search inside training | Nearly all | Being tried; flat so far |

## The ten ideas, ranked

Gains are **my guesses** for win rate against c08, not measurements. "PC hours" use the late bridge speed, 38.4 games/s (median).

| # | Idea | Gain | Effort | Cheapest test that would kill it |
|---|---|---|---|---|
| | **Well established** | | | |
| 1 | Calmer updates + averaged weights | +3 to +6 (2.5 already in hand) | Small | One night on the PC, 1.2M games |
| 2 | Critic that sees all hidden cards | +1 to +4 | Small–medium | Offline critic fit, no games |
| 3 | Consequences of each action as inputs | +1 to +5 | Medium | Offline: does it predict search's choices better? |
| 4 | Faster engine, proven by lockstep games | 0 itself; multiplies the rest | Medium–large | 2× speed with 1,000 identical games |
| | **Promising** | | | |
| 5 | One encoder, separate heads, picks paid by real results | +1 to +3; ends the cycles | Large | 80,000 games: do the parts interact at all? |
| 6 | Extra targets, then a card transformer, several sets | 0 to +5 | Small, then large | Offline fit on stored games |
| 7 | Critic that scores actions (VRPO) | 0 to +3 | Medium | Offline: is the gradient less noisy? |
| 8 | Guess of the opponent's hidden cards as input | 0 to +2 | Small–medium | Offline: does even the *true* hand help? |
| | **Speculative** | | | |
| 9 | Clean action values from many playouts on few states | 0 to +4 | Medium | Do two label sets agree? |
| 10 | One-deck specialist | A diagnostic, not a product | Small | It *is* the test: 3.6 PC hours |

### 1. Calmer updates + averaged weights

- **What:** start from our averaged net. Use 4,000 games per update, 1 pass, learning rate 1e-4, minibatch 8,192. That is as calm as Luca's run. When evaluation goes flat, halve the rate and double the batch. Play the running average.
- **Evidence:** section 2. It is the most consistent finding of this review, and our own averaging test agrees (+2.5 ±1.2 points, 3,000 games).
- **Weak spot:** the big jumps in AlphaDefect are before/after readings with no control arm. Beukman et al. tested dense-reward robotics and physics tasks, not games with one win/loss at the end.
- **Learning rate alone may not do it.** In Beukman et al., no learning rate fully rescued a run whose steps were too big. More data per update, fewer passes or a tighter clip did.
- **Kill:** 300 updates × 4,000 games = 1.2M games, 8.7 PC hours. That is 104M decisions; AlphaDefect's jumps came within roughly 65–170M of the change (my estimate from its update counts). Drop it if the new average does not beat `avg-1060-1960` by 2 points over 6,000 paired games (about ±0.85).

### 2. Critic that sees all hidden cards

- **What:** the training-only value net also sees both hands, both libraries and the next draws. The playing net never does.
- **Evidence:** +3.8 points (Dou dizhu), +6.3 (Mahjong). Section 2.
- **Watch out:** give it the normal observation *too*. A critic that sees only the hidden state gives biased gradients ([Lambrechts et al.](https://arxiv.org/abs/2501.19116)). Our earlier card-reading critic memorised games, so use summed card features, dropout and the rolling window.
- **Kill:** `critic_fit.py` already compares these critics offline. Drop it if held-out explained variance rises by less than 0.05 over the run's own design (`dense`) fitted on the same games. For scale, the live critic was at 0.413 ±0.011 (last 100 updates).

### 3. Consequences of each action as inputs

- **What:** numbers the rules already fix, with no playouts. Examples: which untapped blockers can kill or trade with this attacker; opponent's life if unblocked; does this removal kill the target; mana left and what is still castable; my life after their full attack.
- **Evidence:** removing them cost AlphaDefect 8.3 points (4.6–12.0; 1,000 seeds). Adding "distance to a knockout" gave [LumenLiquidity](https://www.kaggle.com/competitions/pokemon-tcg-ai-battle-challenge-strategy/writeups/7th-place-solution-for-the-ptcg-ai-battle-challeng) +4.3 (1,500 games per arm, z 2.5). Simulating each option gave [palsystem](https://www.kaggle.com/competitions/pokemon-tcg-ai-battle-challenge-strategy/writeups/new-writeup-1788449799640) about +2.
- **Weak spot:** our net already sees the heuristic's score for each action, which holds part of this.
- **How:** add them through weights that start at zero, as AlphaDefect did, so c08 plays the same until it learns to use them.
- **Kill:** re-play the 600 searched games with the new numbers. Drop it if a small ranker with them matches the search's confident choices (5,489 decisions, split by game) less than 2 points more often than one without.

### 4. Faster engine, proven by lockstep games

- **What:** speed up phase itself (legal moves are 44% of search time, state copies about 25%). Keep today's build as the referee.
- **Evidence:** section 5. It adds no strength alone. At 2×, AlphaDefect's 1.3–2.1B decisions take 2.2–3.6 days on the PC.
- **Pays only after idea 1.** More games on the old recipe bought nothing measurable for 900 iterations.
- **Kill:** cached legal moves plus cheaper copies give less than 2×, or any of 1,000 seeded games differs at any decision without a known reason.

### 5. One encoder, separate heads, picks paid by real results

- **What:** one card encoder for draft, build and play. Each part has its own policy head, value head, exploration bonus and advantage scaling. Pick credit runs from pick to pick and ends in the real result.
- **The value head over pools takes over the scorer's job.** It learns from every game, so it never goes stale and there are no refit cycles. That is the continuous feedback the cycles lacked.
- **It is affordable.** My arithmetic: 12 games per 8-seat draft at 38.4 games/s gives about 2.2M drafted decks a day, each with 3 real games. The scorer saw about 1M labelled games in total.
- **Evidence:** AlphaDefect (works, no staged control) and ByteRL (81% joint, 68% alternating). Against: two collapses. Section 1.
- **Kill, two cheap tests first:**
  - *Do the parts interact?* Measure the final drafter's edge over an older drafter twice: gae08 plays all decks, then c08 plays all decks. 40,000 games each, 35 PC minutes in all, about ±0.7. If the edge changes by less than 1 point, staged training loses little.
  - *Is there more to learn from results?* Fit a value net on pools and decks from the stored games. If it cannot beat the linear scorer on held-out games, there is nothing extra to pass back. (Another study here appears to be fitting deeper scorers.)

### 6. Extra targets, then a card transformer, several sets

- **What, cheap step:** predict life totals, board and card fates a few turns ahead.
- **What, big step:** a small transformer over cards and options. Each card = learned ID + rules features + text. Train on several sets, and hide IDs part of the time.
- **Evidence:** nearly every strong system has both, but I found **no clean MLP-versus-transformer test**.
- **Cost:** transformers need batched GPU inference. Our net runs on the CPU and is only 7% of search time.
- **Kill:** `net_study.py` can test both offline. Drop either one if its held-out gain interval includes zero.

### 7. Critic that scores actions (VRPO)

- **What:** the critic scores every legal action with all cards visible. The training signal then averages over what the policy *might* have done, which removes the noise of sampled actions.
- **Evidence:** [VRPO](https://arxiv.org/abs/2605.19235) beat PerfectDou by 0.152 points per game (standard error 0.004; 100,000 duplicate deals), passed it at about 40% of the steps, and costs about 5% more compute.
- **Weak spot:** 2.65B steps on four RTX 5090s (16× our decisions). One paper.
- **Kill:** with `ppo_noise.py`, same games: drop it if gradient noise falls by less than 1.5×.

### 8. Guess of the opponent's hidden cards as input

- **What:** expected counts of the cards they may hold, from their colours, what they played and what our own drafters pick.
- **Evidence:** +4.9 points (2.7–7.1; 2,000 games) for [KawattaTaido](https://www.kaggle.com/competitions/pokemon-tcg-ai-battle-challenge-strategy/writeups/new-writeup-1787373273295).
- **Weak spot:** Pokémon deck lists are nearly public. Limited decks are not, so expect less.
- **Kill:** give a value net the *true* hand. If that adds under 0.02 explained variance, a guess cannot matter. `critic_fit.py` can show this.

### 9. Clean action values from many playouts on few states

- **What:** take a few thousand states where the top moves are close. Run hundreds of paired playouts each and drop bad moves early. Teach the net the measured win-rate *differences*, with a pull towards c08.
- **Evidence:** [Cox & Chao](https://www.kaggle.com/competitions/pokemon-tcg-ai-battle-challenge-strategy/writeups/new-writeup-1788899222020) kept about 80% of search's gain this way (+19.5 points over a heuristic; 33,183 states, 22.2M playouts). [Tesauro & Galperin 1996](https://papers.nips.cc/paper_files/paper/1996/file/996009f2374006606f4c0b0fda878af1-Paper.pdf) needed about 10,000 playouts per move to split close backgammon plays. [Dimitrakakis & Lagoudakis](https://arxiv.org/abs/0805.2027) cut playouts up to 10× by dropping settled states early.
- **Weak spot:** the big win started from a weak heuristic, not from a trained net.
- **Kill:** label 500 states twice. Stop if the two sets pick the same best move less than 80% of the time where the gap is over 3 points.

### 10. One-deck specialist

- **What:** fine-tune c08 on one fixed pair of decks for 500,000 games (3.6 PC hours).
- **Why:** it tells us whether headroom exists. Pokémon specialists gained 5–25 points on their own deck, and one team's levelled off after about 500,000 games.
- **Read it like this:** +5 or more means breadth is the limit, so more data and better card inputs should pay. Under +2 means the recipe is the limit even on an easy problem, so do ideas 1–3 first.

### Suggested order

1. Now, offline: the kill tests for 2, 3, 7 and 8. They share the stored c08 games.
2. First free night on the PC: idea 1. The PC is busy with `play-expert`, so this is your call.
3. If idea 1 climbs: one long run of 1–2B decisions with 1, 2 and 3 together, on the faster engine.
4. Then idea 5, starting from that net.

## 1. Joint deck and play training

| System | Nets | What the deck part was paid | Result | Distance from us |
|---|---|---|---|---|
| [AlphaDefect](https://arxiv.org/abs/2611.31076) | One encoder; separate heads for picks and fights | Boss and win rewards. Credit runs pick to pick, not through each fight step | 62–77% at top difficulty. No staged control | Closest. 8–12× our decisions. Single-player |
| [ByteRL, LOCM](https://arxiv.org/abs/2303.04096) | One net, one value function for 30 picks + battle | Win or loss only, passed back by the value function | Same budget against the same rival: joint 81%, alternating 68%, evolved picks 64.7%. On LOCM 1.5: 65.5% and 56.5% against the evolved arm | Simple game, 160 cards. Final model about 130B samples (760×) |
| [ByteRL, Hearthstone](https://arxiv.org/abs/2303.05197) | One net per hero (+6.5 points over one shared net) | Win or loss | Beat a top-10 China player. Letting it also choose the hero collapsed to one hero | 8 GPUs × 2 days per variant |
| [Ataraxos, Stratego](https://arxiv.org/abs/2511.07312) | Two nets, trained on the same games | Final result only | 15–1–4 against the best human. One net was rejected by argument, not by test | 208B decisions (1,200×) |
| [JueWu, Honor of Kings](https://arxiv.org/abs/2011.12692) | Separate win predictor + tree search, added after play training | The predictor, fitted on 30M match samples | Beat picking the highest-win-rate heroes | 35,000 CPUs. Ten picks |
| [Luca, Pokémon](https://www.kaggle.com/competitions/pokemon-tcg-ai-battle-challenge-strategy/writeups/new-writeup-1784257142000) | Tried one net for both | Win or loss | Settled on one odd stalling deck; the edge faded; dropped | Won 1st of 6,807 without it |

- **Joint beat staged in the only controlled test I found** (ByteRL). It was one game, at large scale.
- **Deck-specific tricks failed.** AlphaDefect tried five: counterfactual labels for picks, a push towards archetypes, ranking picks by value, double pick samples, and a reward for deck value. None helped. Forcing an archetype cost 6–12 points. Our card-swap pilot found no signal either.
- **Parts want different settings.** AlphaDefect: exploration bonus 0.05 for picks, 0.01 for fights. Ataraxos: more exploration and a higher learning rate for setups.
- **Collapse is the main risk.** AlphaDefect also saw its nets narrow to fewer strategies. Eight-seat drafts may push back, since copies compete for the same cards (my reasoning, untested).
- **The league part of ByteRL** ("optimistic smooth fictitious play") is, in practice, 60% games against itself and 40% against chosen past versions. I saw no test of it alone. We already use 20% past nets.
- **Scale does not replace recipe.** AlphaDefect reports another PPO agent at 1.0–1.8B decisions that won 8% (earlier game version).

## 2. Noise

### Step size against noise

| Run | Decisions per update | Gradient steps | Learning rate | Rate × steps per 1M decisions |
|---|---|---|---|---|
| **Ours** | 86K | 63 (3 passes) | 3e-4 fixed | **0.220** |
| AlphaDefect, Silent, at the end | 131K | 32 (2 passes) | 1e-4 | 0.024 |
| AlphaDefect, Ironclad, at the end | 131K | 16 (2 passes) | 3.75e-5 | 0.005 |
| Luca | 131K | 16 (1 pass) | 1e-4 | 0.012 |
| palsystem | 262K | 16 (1 pass) | 1e-4 | 0.006 |

The last column is my own crude measure. Nets and optimisers differ.

| Source | Change | Effect | Control arm? |
|---|---|---|---|
| Beukman et al. | Stay closer to the previous policy, or collect more per update | Flat runs start learning again; undoing it brings the plateau back | Yes, 5 seeds |
| AlphaDefect | When flat: halve the rate, double the batch | 46→56%, 29→47%, 53→63%; in a repeat run 35→47% | No |
| Ataraxos | Remove annealing | Weaker (3 seeds) | Yes |
| AlphaDefect | Averaged weights | +4.4 (p 0.013), +4.8 (p 0.006), +2.4 (p 0.18), −0.4 (p 0.93) | Yes, 500–1,000 seeds |
| [Generals](https://arxiv.org/abs/2606.23348) | Averaged weights | +65 Elo on average from iteration 4,000; +32 at 39,000 | Yes |
| [goonew](https://www.kaggle.com/competitions/pokemon-tcg-ai-battle-challenge-strategy/writeups/new-writeup-1789312296888) | Average of 64 checkpoints | 79.2→83.5% | Yes |
| AlphaDefect | Distil many checkpoints into one net | +6.4 (3.1–9.7) for one character; −0.9 (−4.0 to +2.2) for another | Yes |
| **Ours** | Average of i1060–i1960 against c08 | **+2.5 ±1.2** (3,000 games) | Yes |

- **Our Wingspan batch test does not refute this.** 4,000 games per update was slightly worse than 1,000 at equal games, but early in training. The theory predicts that: big batches are slower early and end higher.
- **Batch size:** [OpenAI Five](https://arxiv.org/abs/1912.06680) got 2.5× faster progress from 8× the data per step. [Noise scale](https://arxiv.org/abs/1812.06162) grows tenfold or more during training, so a batch that was fine early is too small later.
- **Single checkpoints mislead.** At AlphaDefect's plateau, checkpoints from the same flat stretch varied by 1.2 points (standard deviation). Judge averages, not snapshots.
- **Keep some deals unused.** One of AlphaDefect's search gains shrank from +5.8 to +4.2 on deals never used for choosing.

### Critics that see hidden cards

| Source | Effect |
|---|---|
| [PerfectDou](https://arxiv.org/abs/2203.16406) (Dou dizhu, 1B steps) | 52.4% with, 48.6% without (100,000 decks) |
| [Mahjong, 2022](https://ieee-cog.org/2022/assets/papers/paper_103.pdf) (one server, 3 days) | Value error 6.36→4.44; +6.3 points in the full game |
| [Suphx](https://arxiv.org/abs/2003.13590) (Mahjong) | Helped; plot only, no number |
| AlphaDefect | Used (draw order, coming fights). Never tested alone |

### Taking luck out

- [AIVAT](https://arxiv.org/abs/1612.06915) cut the spread of poker results by 68%, about 10× fewer hands. The Mahjong paper's learned version gave +1.4 to +2.1 points in training.
- AlphaDefect tried one in training. It cost 42% of throughput and was switched off.
- **Not worth building for our arenas.** 3,000 paired games take 3 minutes on six Mac threads and give ±1.2 points. Playing more is cheaper. It could pay for slow searched agents.
- [VinePPO](https://arxiv.org/abs/2410.01679) replaces the critic with extra playouts from saved states: error 0.03 against 0.11. That is language-model maths, not games. AlphaDefect's practice fights from saved states made no measurable difference late in training (+0.8, −3.0 to +4.6).

## 3. Search as a teacher

| System | Learning from search | Search at play time |
|---|---|---|
| AlphaDefect | Four tries, no gain kept (one measured: −0.1, −3.3 to +3.1) | +2.4 to +5.8 with 32 simulations; 128 and 256 no better |
| [Abhyuday & Sebastian](https://www.kaggle.com/competitions/pokemon-tcg-ai-battle-challenge-strategy/writeups/new-writeup-1789299468643) | 43→30%; copying choices 45→28% | Weak net 38→55–65%; strong net 52→38% |
| KawattaTaido | Value head retrained on search values: worse (38.8%) | +1.8 ±1.6 |
| [Petit Canard](https://www.kaggle.com/competitions/pokemon-tcg-ai-battle-challenge-strategy/writeups/new-writeup-1787069823045) | AlphaZero-style failed | +6.4 |
| [Dipam](https://www.kaggle.com/competitions/pokemon-tcg-ai-battle-challenge-strategy/writeups/team-unown-gradiant-solution-all-decks-on-hand) | Helped early, gone after 1B steps | – |
| LumenLiquidity, Luca | Nothing | Luca: nothing |
| ByteRL, LOCM | 36–56% at equal budget; the best faded to 51% | – |
| Ataraxos | Not used | +123 Elo. Without a pull to the net's own policy: −362 |
| **Ours** | Brass failed four ways; `play-expert` flat after 7 rounds | **0.580 ±0.050** |

- **Why it probably fails here:** 32 simulations over 4 moves is 8 playouts each. That is ±0.18 (one standard error) per move before pairing, while good moves differ by a few points. So the labels are mostly luck (my reading).
- **More simulations did not help.** AlphaDefect: 32 did as well as 256, and even a search that saw the true future gained only 2.8 points more (0.0–5.5). Its authors blame the value net. Ours: 32 and 64 tie. Our search plays to the end instead of asking a value net, so our limit may be a different one.
- **Gumbel, playout caps, forced playouts** (covered in our earlier report) fix visit-count targets in games without luck. They do not make a playout less lucky. One [KataGo](https://github.com/lightvector/KataGo/blob/master/docs/KataGoMethods.md) idea does carry over: extra value targets a few turns ahead, which are less noisy than the final result.
- **Counter-example:** [MageZero](https://github.com/WillWroble/MageZero) (real Magic rules, one deck per net) went from 16% to 66%. It began from a weak pilot, and its training search could see hidden cards.

**Hidden information**

- [Student of Games](https://arxiv.org/abs/2112.03178) and [Obscuro](https://arxiv.org/abs/2506.01242) must list the possible hidden states. Obscuro handled 1M–1B of them, and its authors say more complex games will not work directly. Magic hands plus libraries are far beyond that.
- What fits a wide game: sample hidden worlds, play short lines to a value net, then take one small step from the net's own policy ([update equivalence](https://arxiv.org/abs/2304.13138), Ataraxos).
- In a cut-down Magic (creatures and lands only), [Cowling et al. 2012](https://eprints.whiterose.ac.uk/75050/1/EnsDetMagic.pdf) went from 23% to 50.5% against an expert rule player with better sampling. Ten times the simulations added only 1–2 points. More worlds beat deeper trees.

## 4. Representation

| Test | Result |
|---|---|
| Remove card identities (AlphaDefect) | 57.3% → 0 of 1,000 runs won |
| Remove engine-computed consequences (AlphaDefect) | −8.3 (−12.0 to −4.6) |
| New game version, about 270 new IDs, no retraining (AlphaDefect) | 76.9% against 76.7% before (unpaired) |
| Same net on a different character (AlphaDefect) | 0 of 192 |
| One-team net against 64-team net ([VGC-Bench](https://arxiv.org/abs/2506.10326), 1,000 games) | Specialist wins 0.698 on its team; generalist wins 0.669 on 72 unseen teams |
| Card meaning features on held-out cards (goonew) | 50.9% action match against 43.0% |
| Same ability text on another card (LumenLiquidity) | Did not transfer |

- **IDs carry most of the strength. Features and text help new cards, but only partly.** Breadth has to be trained, and it costs strength on any one deck.
- **Size:** 5.7× wider was no better in equal time (LumenLiquidity). 4× bigger changed nothing (Abhyuday & Sebastian). [Hearthstone Battlegrounds' TavernAgent](https://arxiv.org/abs/2610.33845) uses 18M, the best of three sizes. AlphaDefect has 19.5M, but only 4.7M in the encoder.
- **Against that:** in perfect-information board games, strength does grow with net size ([Neumann & Gros](https://arxiv.org/abs/2210.00849)).
- **Cost:** [ygo-agent](https://github.com/sbl1996/ygo-agent) (Yu-Gi-Oh, card tokens plus text) reports over 100M games, 32 RTX 4090s for 5 days. New cards without training were still on its to-do list.

## 5. Fast simulators

| Simulator | Speed | How it was kept faithful |
|---|---|---|
| sts2-sim (AlphaDefect, C# rewrite) | 25 h instead of 2.7 days, but also with 4 GPUs and 4× the engines | Same seed and moves in both; every decision compared. **First try: 647 of 1,000 whole runs matched.** After 11+ fixes: 1,000. Net trained in it: 69.3% (66.4–72.1) in the real game, against 71.3% |
| An earlier Rust copy (AlphaDefect) | 30–50× | Matched 98–99% of steps on random decks, then diverged at once on real boss fights. Withdrawn |
| TavernGym (TavernAgent, Rust) | 190–280 games/s per core | 46 rule fixes, found by replaying live games |
| [pkmn/engine](https://github.com/pkmn/engine) | 1,653× Pokémon Showdown | They *patch the slow engine* to remove needless randomness, run both from one seed, and keep every failure as a test |
| Generals (JAX) | 78× on the same CPU | 145 tests; exact replay of 10,000 real games |
| goonew (CUDA port) | 2.08M choices/s on an RTX 3090 | About 30,000 lines ported; seeded comparison |
| [Pgx](https://arxiv.org/abs/2303.17503) (JAX board games) | 10–100× Python libraries | Different kind of game |

- **"99% of steps match" is not good enough.** Compare whole games, decision by decision, on decks the agent really plays. Rare cards stay almost untested.
- **For us: speed up phase, don't rewrite it.** The CUDA ports cover about 1,267 Pokémon cards, whose rules are simpler than Magic's (my judgement).
- **What speed bought:** 20–390× our decisions for the Pokémon winners. But one team did 67M games on [one home PC](https://www.kaggle.com/competitions/pokemon-tcg-ai-battle-challenge-strategy/writeups/liamk-ptcg-strategy-writeup) in two months, held steady by a pull towards a frozen older net.

## What this says about NEXT_BRIDGE_IDEAS.md

| Idea there | What I found |
|---|---|
| 1. Search-guided training, value targets from search | Weakest support of all. I would let `play-expert` end at its own 10-round rule and keep search for play time |
| 2. Find where the net is wrong | Good. It should decide which consequence inputs to build (idea 3) |
| 3. Draft reward from card swaps | AlphaDefect's version found no gain. Our pilot found none. 40 games per swap is about ±22 points (unpaired), against card effects of a point or two |
| 4. Drafting against itself | Fine; not the bottleneck |
| 5. Event-driven cycles | Better: no cycles. Train all parts on the same games (idea 5) |
| 6. Harder yardsticks | Supported. Add a set of deals that is never used for choosing |
| 7. A DSK arm from day one | Supported. Expect partial transfer at best |

**Also not worth starting now:** a bigger MLP, a large league, reward shaping (a shaped reward's lead shrank from 150 to 90 Elo between 24 and 48 hours in Generals), a GPU rewrite of the engine.

## How far to trust this

- **Closest to us in size and kind:** AlphaDefect (8–12× our decisions), LumenLiquidity (21×, one RTX 4090), Mahjong 2022 (one server, 3 days).
- **Much larger than us:** Luca (300–390×), palsystem (95×), ByteRL LOCM (about 760×), Ataraxos (1,200×), JueWu, Student of Games.
- **Unlike Magic:** AlphaDefect is single-player, so no opponent adapts, and it had small progress rewards. Pokémon uses fixed, mostly known decks. Stratego and Generals have little or no card luck. Beukman et al. is robotics and physics.
- **Weak kind of evidence:** the Kaggle write-ups are self-reported, and most changes were tested once. AlphaDefect trained each character once and says most parts were never tested alone.
- **Human data:** several Pokémon teams started from human games, and TavernAgent trained against boards built from human play. Our rule forbids both. AlphaDefect's final nets used none, apart from one early reward term for one character.

## Not checked

- I read many papers as filtered excerpts, not cover to cover: Suphx, PerfectDou, AIVAT, OpenAI Five, noise scale, Student of Games, Obscuro, VGC-Bench, Cowling, KataGo's notes, JueWu, Pgx.
- I could not open the LOCM drafting-by-RL papers (Vieira et al.; the site is down) or the 26th-place Pokémon write-up. I did not read the Balatro agent that uses separate shop and play nets.
- I did not run any code from these projects or check their claims.
- I did not test whether our updates are really too noisy. `ppo_noise.py` and `ppo_steps.py` are measuring that now. If they show a clean signal at 1,000 games per update, idea 1 drops in rank.
- Our figures for engine profile, search gain and departures come from earlier reports.
- Earlier reports already cover Gumbel MuZero, KataGo's ablations, DouZero, ReBeL, DeepNash and card-text models, so I did not repeat them.
