# Measure the noise before choosing search

For stochastic, hidden-hand, point-scoring euro games like Wingspan, the published evidence points one way. **Cheap model-free self-play (PPO, REINFORCE with a baseline, or Deep Monte-Carlo) on a fast simulator, with a margin reward, is the strongest default. Add search where it measurably beats the noise floor, and use it in the cheap Gumbel form.** Equilibrium machinery (CFR, ReBeL, R-NaD) and full leagues are only justified when bluffing or strategic cycling is central, and neither is true of engine-builders.

The reason is noise. A tree search ranks moves by Q-value differences. In a dice-and-draw game those differences are small, and a few hundred determinized simulations measure them poorly. A policy-gradient learner simply averages over chance by playing far more games. The successes fit that pattern:

- Big 2 (PPO): beat humans after about 3M games on one PC.
- DouDizhu (DouZero, Deep Monte-Carlo): beat the MCTS-based DeltaDou in about 10 days, where DeltaDou needed more than 2 months plus supervised initialization.
- A 5,600-run benchmark found tuned PPO beat CFR-style and population methods on imperfect-information games.

None of this has been tested head-to-head on a euro game at equal compute, so a few hours of diagnostics should settle the question for each new game. Those diagnostics are:

- outcome variance from a fixed state;
- Elo or margin as a function of simulation count;
- root Q spread compared with Q standard error;
- value explained variance by turn;
- a checkpoint cross-play matrix.

Your Wingspan agent fits the failure mode the literature predicts, with near-uniform priors and root Q gaps of about 0.01. The top recommendation is to run three things side by side and compare them at equal wall-clock against bmboucher's net:

- the Gumbel completed-Q target already built into `mcts.rs`, at 16–32 simulations;
- a PPO/REINFORCE self-play baseline on your own engine;
- diagnostics that say which of the two is limited by noise.

## Four game properties decide the setup, not algorithm fashion

There is no authoritative published guide for choosing an RL algorithm per game. The evidence is scattered across poker, Go, card games and Atari, and the rest of this section is a synthesis of it ([Rudolph et al.](https://arxiv.org/html/2502.08938v3); [OpenSpiel](https://openspiel.readthedocs.io/en/latest/algorithms.html)). Four properties do most of the work.

**1. How much chance there is, measured as outcome noise per decision.** KataGo's own diagnosis is that the outcome target is "highly data-limited, with only one noisy binary result per entire game." In a dice- or draw-heavy game that single result is noisier still ([Wu 2019](https://arxiv.org/pdf/1902.10565)). There is a formal way to split outcome variance into what the players' choices explain and what chance explains ([Cloud & Laber](https://ar5iv.labs.arxiv.org/html/2009.04834)). The same split tells you two practical things:

- how many games each value target needs;
- the ceiling a value head can reach.

**2. Whether hidden information is strategic or just future draws.** Perfect-information Monte Carlo, i.e. determinization, works when three conditions hold ([Long et al., AAAI 2010](https://ojs.aaai.org/index.php/AAAI/article/view/7562)):

- outcomes don't hinge on one specific hidden card (high "leaf correlation");
- hidden information comes out quickly during play (fast "disambiguation");
- the bias is near neutral.

Hand-building euro games mostly satisfy all three. Poker and Stratego do not: in those games a deterministic, honest policy can be exploited directly ([DeepNash](https://ar5iv.labs.arxiv.org/html/2206.15378)).

**3. How many simulations you can afford relative to the number of actions.** Visit-count policy targets need enough simulations to separate the candidate moves. Below that point, standard AlphaZero/MuZero stops improving the policy at all ([Danihelka et al. 2022](https://object.cloud.sdsc.edu/v1/AUTH_da4962d3368042ac8337e2dfdd3e7bf3/ml-papers-txt/ICLR/2022/policy_improvement_by_planning_with_gumbel__15d5fc26.txt)).

**4. Whether strength is transitive, and how many players there are.** Plain latest-versus-latest self-play is only guaranteed to keep improving in monotonic games. Real games look like "spinning tops": non-transitivity is largest at intermediate skill ([Czarnecki et al.](https://ar5iv.arxiv.org/html/2004.09468)). With three or more players there are no equilibrium guarantees at all ([Pluribus](https://par.nsf.gov/servlets/purl/10119653)).

The table below maps these properties onto families of methods. It is a synthesis of the cited evidence, not a published standard.

| Game property (measured cheaply) | Favors | Disfavors |
|---|---|---|
| Deterministic, sharp tactics, steep Elo-vs-sims curve | AlphaZero/MuZero, KataGo tricks | Pure model-free PG |
| Heavy chance, fast simulator, flat Elo-vs-sims | PPO/REINFORCE/DMC with many games; Gumbel search at 2–32 sims | 200–800-sim AlphaZero |
| Hidden info is mostly future draws, little signalling | Determinized MCTS or info-set net plus sampled search; model-free PG | CFR, ReBeL, Student of Games |
| Hidden info is strategic (bluff, deployment), 2p zero-sum | R-NaD, MMD, high-entropy PPO, ReBeL if belief states are small | Deterministic search policies |
| Huge combinatorial action set | Option-scoring heads that read action features (DouZero, choice encoders) | Fixed logit heads |
| Significant rock-paper-scissors cycles at the frontier | Past-checkpoint pools, PFSP, league; Nash-averaged evaluation | Latest-vs-latest only; Elo |
| 3+ players, point scoring | Per-seat value vector (max^n), margin or rank utility, mixed-seat pools | Paranoid backup; zero-sum [1, −1, −1] payoffs |

## Search pays only when its Q differences beat the noise

AlphaZero-style training turns search into a policy target: the network learns the root visit distribution. That only works when the search can tell good moves from bad ones. Danihelka et al. prove that the visit-count target can fail to improve the policy when simulations are few relative to the number of actions. On 9x9 Go, **MuZero fails to learn with 16 or fewer simulations, while Gumbel MuZero "learns reliably even with 2 simulations."** Measured in training steps against MuZero at 200 simulations, Gumbel was **5.9x faster at n=32 and 24.3x faster at n=4**.

Gumbel makes three changes:

- it samples root candidates without replacement using Gumbel-Top-k;
- it allocates simulations among them by Sequential Halving;
- it trains on a "completed-Q" target, softmax(logits + σ(completedQ)), where unvisited actions get zero advantage.

The completed-Q part is essential. Without it, the TRPO/MPO-style variants produced no policy improvement ([Danihelka et al.](https://object.cloud.sdsc.edu/v1/AUTH_da4962d3368042ac8337e2dfdd3e7bf3/ml-papers-txt/ICLR/2022/policy_improvement_by_planning_with_gumbel__15d5fc26.txt)). The authors also say the gain is largest when simulations are few relative to actions. With many simulations, plain AlphaZero works well.

The independent MiniZero replication tempers the claim:

- On 9x9 Go, AlphaZero at 200 simulations beat every Gumbel setting at 2 or 16 simulations, when compared per training iteration.
- On Othello, **Gumbel at 2 simulations roughly matched AlphaZero at 200 simulations at equal wall-clock**. The per-iteration costs were 23 s against 379 s.
- A schedule that ramps simulations progressively from 2 to 200 finished strongest in both games ([MiniZero](https://ar5iv.labs.arxiv.org/html/2310.11305)).

For a compute-limited project, the equal-wall-clock result is the one that matters.

Stochastic MuZero extends search to chance by learning afterstates and chance codes. It reportedly matches AlphaZero-with-a-true-simulator on backgammon and 2048 ([ICLR 2022](https://iclr.cc/virtual/2022/poster/6832)). The LightZero benchmark, however, found it only marginally better than MuZero in stochastic environments ([LightZero](https://arxiv.org/pdf/2310.08348)). When you already have an exact engine, explicit chance nodes or sampled chance with determinization do the same job without the learned model.

### KataGo's general techniques compound to roughly 9x

KataGo surpassed ELF on about **1.4 GPU-years against ELF's roughly 74**. Its ablations show where the savings came from ([Wu 2019](https://arxiv.org/pdf/1902.10565)). Removing each component cost the following training-time factor:

| Component | Training-time factor if removed |
|---|---|
| Auxiliary ownership and score targets | 1.65x |
| Global pooling | 1.60x |
| Game-specific features | 1.55x |
| Playout cap randomization | 1.37x |
| Auxiliary policy targets | 1.30x |
| Forced playouts with policy-target pruning | 1.25x |

How the techniques work:

- **Playout cap randomization.** A full search runs on 25% of moves, and only those moves are recorded as policy targets. All other moves use a cheap search, so many more games feed the value target.
- **Policy-target pruning.** Exploration playouts are stripped out of the visit distribution before it becomes a target.
- **Auxiliary heads.** These follow KataGo's general rule: when a target can be written as a sum of sub-events, predicting the sub-events helps, because it localizes credit assignment.

Value-target research points the same way. On Connect-Four and Breakthrough, targets that mix the game outcome z with search values (soft-Z, A0C, A0GB) beat the pure outcome target and trained faster ([Willemsen et al. 2021](https://ir.cwi.nl/pub/30870)).

In a euro game, the analogues of KataGo's score and ownership heads are per-player final-score heads and per-scoring-category heads. Train them as auxiliary losses, not blended into the value. The repo's own `TRAINING_LESSONS.md` reached the same conclusion about win/score blends.

### Determinization works in euro games but leaks in two ways

Determinization (sample the hidden state, then search as if it were known) has two known pathologies ([Browne et al. survey](http://cs.gettysburg.edu/~tneller/cs371/mcts-survey.pdf)):

- **Strategy fusion:** the search picks different moves in worlds the player cannot actually tell apart.
- **Non-locality:** it ignores what the opponent knows.

ISMCTS reduces strategy fusion by searching over information sets ([Świechowski et al.](https://arxiv.org/pdf/2103.04931)). Even so, strong agents for hidden-hand tabletop games use determinized or chance-node AlphaZero without any game-theoretic machinery:

- the cestpasphoto CPU AlphaZero reports beating benchmark bots at Catan, Splendor and Santorini ([GitHub](https://github.com/cestpasphoto/alpha-zero-general));
- 7 Wonders Duel's ZeusAI won **26 of 38 games against top Board Game Arena players**, using about 420k self-play games and up to 1k simulations ([arXiv 2406.00741](https://arxiv.org/html/2406.00741v1));
- in Skyjo, auxiliary winner and rank heads added **+194 Elo** to MuZero ([arXiv 2603.27751](https://arxiv.org/abs/2603.27751)).

The cheaper bug to check for is an oracle leak. PokeZero's search reads the opponent's hand straight from the engine, which inflates its tree statistics ([PokeZero](https://github.com/dhruvcharan13/PokeZero)).

## Model-free self-play wins where simulators are fast and chance is heavy

Search-free agents have reached the top in hidden-information card games that resemble Wingspan more than Go does.

- **Big 2 (PPO).** Charlesworth's 4-player agent used PPO with GAE. All four seats were the *current* network, with no pool. Hyperparameters were left untuned: γ=0.995, λ=0.95, entropy 0.02, clip 0.2, 4 epochs. The reward was a zero-sum card-count margin. It trained on **about 3M games in 2 days on one 4-core PC with a GPU**, and seven humans averaged −0.96 ± 0.38 per game against it ([arXiv 1808.10442](https://arxiv.org/pdf/1808.10442)). A 2026 controlled Big 2 study found PPO beat Q-learning-family methods, and that current-policy self-play beat checkpoint pools under a fixed budget. Only the abstract was available, so there are no numbers ([arXiv 2605.28863](https://arxiv.org/abs/2605.28863)).
- **DouDizhu (DouZero).** DouZero regresses Monte-Carlo returns onto a Q-network that reads state and action features. It does no search. It **ranked first of 344 bots on Botzone and beat DeltaDou**, the AlphaZero-like agent with Bayesian hand inference, which "takes more than two months to train" even with supervised initialization. DouZero ran on a single 48-core, 4-GPU server. The authors' explanation is that search with hidden information needs expensive belief inference, while cheap parallel rollouts make Monte-Carlo variance affordable ([Zha et al.](https://arxiv.org/pdf/2106.06135)).
- **DouDizhu (PerfectDou).** PerfectDou trains a PPO critic that sees all hands while the policy acts on imperfect information ([arXiv 2203.16406](https://arxiv.org/abs/2203.16406)). Its own repo shows near-parity with DouZero, though: **47.9% against DouZero-ResNet** ([repo](https://github.com/godmoves/perfectdou)).
- **Mahjong (Suphx)**, an RL agent with oracle guiding, reached a stable rank above 99.99% of ranked human players ([arXiv 2003.13590](https://arxiv.org/abs/2003.13590)).
- **Hanabi.** MAPPO, with its centralized critic, matched or beat Q-learning-based SAD ([Yu et al.](https://arxiv.org/html/2103.01955v4)).

The strongest systematic evidence is Rudolph et al.'s **5,600-run, 278k CPU-hour benchmark**. Tuned PPO, PPG and MMD reached lower exploitability than NFSP, PSRO, ESCHER and R-NaD. The best entropy coefficients were **0.05–0.2, far above the library defaults** ([arXiv 2502.08938](https://arxiv.org/html/2502.08938v2)).

The common recipe across these successes has five parts:

- legality masking;
- γ close to 1, with λ of 0.95 or a full Monte-Carlo return;
- about 4 epochs per batch and clip ε ≤ 0.2;
- value and advantage normalization;
- an entropy bonus that you actually sweep.

MAPPO adds three more rules: always normalize values, keep ε below 0.2, and give the critic global information ([Yu et al.](https://arxiv.org/html/2103.01955v4)). DouZero adds a point about action design: a fixed classifier head "cannot use the action features to reason about previously unseen actions." DQN and A3C scored under 20% against rule-based DouDizhu bots even after 20 days ([Zha et al.](https://arxiv.org/pdf/2106.06135)). Scoring each legal option from its features fixes that. bmboucher's Wingspan choice encoder does exactly this.

**Pitfalls:**

- **Entropy collapse.** bmboucher raises entropy to 0.05–0.1 when the setup policy collapses early ([TRAINING.md](https://github.com/bmboucher/wingspan/blob/main/docs/TRAINING.md)).
- **Loss divergence.** His setup-model run diverged to a loss of −149 ([same](https://github.com/bmboucher/wingspan/blob/main/docs/TRAINING.md)).
- **Weak conversion in multiplayer.** In a Catan PPO project the agent got more efficient but did not turn that into wins against strong opponents ([Learning to Settle](https://aniaggarwal.github.io/catan-rl)).
- **Sample hunger.** On-policy methods need millions of games, which only pays off with a fast engine.

The reward choice matters too. DouZero found that win-probability and point-difference objectives "encourage different styles," so evaluate with the metric you care about.

**The evidence is not one-sided.** ExIt, a tree-search expert-iteration method, beat REINFORCE on Hex ([Anthony et al.](https://arxiv.org/abs/1705.08439)). A Stanford class project had MCTS beat PPO 65% of the time, though on a deterministic game ([CS224R](https://cs224r.stanford.edu/projects/pdfs/224R_Project_Report.pdf)). No peer-reviewed study compares PPO and AlphaZero at matched compute on the same stochastic tabletop game. The case for PG in chance-heavy games is a strong inference, not a measured law.

## Equilibrium machinery and leagues are for bluffing and cycles

CFR-family methods exist for two-player zero-sum games in which hiding and inferring private information is the game. That family includes Deep CFR, DREAM, ESCHER, belief-state search (DeepStack, Libratus, ReBeL, Student of Games) and equilibrium RL (NFSP, R-NaD, MMD).

- **Guarantees.** Their Nash guarantees hold only in two-player zero-sum games ([Pluribus](https://par.nsf.gov/servlets/purl/10119653)).
- **ReBeL's scaling limit.** ReBeL's network input "grows linearly with the number of infostates in a public state." Its authors call this intractable in games with "very little common knowledge" ([ReBeL](https://arxiv.org/pdf/2007.13544)).
- **Compute.** ReBeL used 90 DGX-1 machines for data generation in heads-up no-limit poker.
- **Student of Games** needed AlphaZero-scale compute and was still much weaker than AlphaZero at Go: it won 2 of 400 games against it ([PMC](https://pmc.ncbi.nlm.nih.gov/articles/PMC10651118)). Against PimBot, a perfect-information-sampling bot for the hide-and-seek game Scotland Yard, it won only 55%.
- **DeepNash** needed about 1,000 TPU nodes for Stratego ([arXiv 2206.15378](https://ar5iv.labs.arxiv.org/html/2206.15378)).

A Wingspan-style game is the wrong regime for all of these. A belief over an opponent's hand drawn from roughly 170 birds dwarfs poker's 1,326 hole-card pairs. Opponents gain little by reading your hand from your plays. Payoffs are scores, and with 3+ players the guarantees vanish anyway.

Population training answers a different question: does latest-versus-latest self-play cycle? In the spinning-top experiments, small populations cycled in every game tested. Above a critical population size, which equals the Nash-cluster size at the current skill layer, training converged ([Czarnecki et al.](https://ar5iv.arxiv.org/html/2004.09468)). There are cheap middle grounds short of a full league:

- **OpenAI Five's pool:** 80% of games against the latest parameters and 20% against past versions, sampled by a quality score ([arXiv 1912.06680](https://arxiv.org/pdf/1912.06680)).
- **AlphaStar's full league** of main agents, main exploiters and league exploiters, which is justified only by strongly cyclic strategy spaces ([DeepMind](https://deepmind.google/discover/blog/alphastar-grandmaster-level-in-starcraft-ii-using-multi-agent-reinforcement-learning/)).

Under cycles Elo "has no predictive power," and an agent's Elo can be inflated by adding copies of agents it beats. Use Nash averaging over a win-rate matrix instead ([Balduzzi et al.](https://arxiv.org/abs/1806.02643)).

For 3–5 player euro games, use a per-seat value vector with max^n backup, as in Multiplayer AlphaZero ([Petosa & Balch](https://arxiv.org/pdf/1910.13012)). Avoid paranoid search, which is over-defensive in low-interaction games ([Nijssen/Winands](https://dke.maastrichtuniversity.nl/m.winands/documents/Multi_Overview.pdf)). Prefer margin or rank utilities to [1, −1, −1] payoffs, which make the losers indifferent among themselves. Engine-builders probably sit near the transitive end of the spinning top, but distinct archetypes could cycle at mid-skill (in Wingspan: egg engines, predators, tucking). No euro game has had its non-transitivity measured, so check with a cross-play matrix rather than assuming.

## Seven cheap experiments predict which setup will work

These experiments cost hours of CPU, not weeks. Run them in the first days on any new game, and again every few generations. All comparisons should use paired, seat-swapped games on common random seeds. Fishtest-style pentanomial pairing gives "a substantial saving of testing resources" ([Fishtest](https://official-stockfish.github.io/docs/fishtest-wiki/Fishtest-Mathematics.html)). In a card or dice game, the RNG seed plays the role of chess's opening book, and the choice of openings alone swung Lc0 results by about 50 Elo ([TalkChess](https://talkchess.com/viewtopic.php?p=783387)). For point games, report mean margin with a confidence interval over pairs.

| # | Experiment | Cost | Reading | Decision |
|---|---|---|---|---|
| 1 | **Noise floor:** about 50 mid-game states × 100–200 reseeded playouts with a fixed policy pair; measure within-state margin SD σ_w, and also SD_pair from self-vs-self pairs | <1 h | Games needed to resolve a gap Δ ≈ (2σ_w/Δ)²; the luck share sets the value head's explained-variance ceiling ([Cloud & Laber](https://ar5iv.labs.arxiv.org/html/2009.04834)) | High σ_w: favor many cheap games, auxiliary score heads, playout caps, long paired evaluations |
| 2 | **Search slope:** one checkpoint at 1, 2, 8, 32, 128, 512 sims against its raw policy | ~1 GPU-h | Elo or margin per doubling; Hex shows a log-linear tradeoff, with 15x test compute replaced per 10x train compute ([Jones](https://ar5iv.arxiv.org/html/2104.03113)) | Steep and persistent: AlphaZero. Flat or shrinking: PG, or Gumbel at 2–32 sims |
| 3 | **Root signal-to-noise:** re-run the same root search with fresh seeds; compare Q gaps between the top moves with Q SE, and check how stable the top-move rank is | <1 h | Gap below SE means the search is choosing on noise | Fewer candidates (Gumbel m), more sims on finalists, better value head, or drop search from training |
| 4 | **Target sharpness:** entropy of the recorded policy targets and KL(target ‖ prior) | free | Targets as flat as the priors means no policy-improvement signal ([Danihelka](https://object.cloud.sdsc.edu/v1/AUTH_da4962d3368042ac8337e2dfdd3e7bf3/ml-papers-txt/ICLR/2022/policy_improvement_by_planning_with_gumbel__15d5fc26.txt)) | Completed-Q target, Q normalization, policy-target pruning ([KataGo](https://arxiv.org/pdf/1902.10565)) |
| 5 | **Value explained variance by turn** against the ceiling from #1 | free | Near the ceiling: value is done. Near 0 until late: long credit horizon | Invest in policy or search; or use bootstrapped/aux targets with γ≈1 ([Willemsen](https://ir.cwi.nl/pub/30870)) |
| 6 | **Swap test:** a strong reference plays turns 1..k and the agent plays the rest, and vice versa | hours | Where in the game the decisions matter | Target that game phase's training signal and recording |
| 7 | **Cross-play matrix** over 10–20 checkpoints, plus a small exploiter run | hours–1 day | 3-cycles via diag(A³), Elo-fit residuals, Nash support ([Czarnecki](https://ar5iv.arxiv.org/html/2004.09468)) | Cycles: past pool or PFSP, with Nash-averaged evaluation. Monotone: latest-self is enough |

Two health checks also cost only logging. For PPO, track clip fraction and KL; a very high clip fraction means saturated updates ([37 PPO details](https://iclr-blog-track.github.io/2022/03/25/ppo-implementation-details)). For AlphaZero, track reducible policy loss, i.e. loss minus target entropy ([lczero-training](https://gh.r-mj.com/daniel-monroe/lczero-training)). For hidden-information engines, add one more test: check that the determinizer can never see the searcher's unknowns.

## Wingspan: the search is sharpening noise

Your numbers form a coherent diagnosis.

**The search scale cannot separate moves.** The c4a value target is sigmoid(margin/25). Near an even position its slope is about 0.01 per victory point, so **a root Q gap of 0.01 is about one VP**. Each child of a 200-simulation root gets a few dozen visits, and each visit evaluates a different determinization. That makes per-child Q standard errors plausibly of the same order as the gap. This is unmeasured, and diagnostic #3 measures it.

**PUCT then follows the prior.** With c_puct = 1.0, a near-uniform prior and Dirichlet ε = 0.25, the exploration term swamps one-VP Q differences. The visit counts echo the prior, the recorded targets come out nearly as flat as the priors, and the network learns what it already believes. This is the visit-count failure mode Danihelka et al. describe, produced here by tiny Q differences rather than too few simulations. It explains why switching the value target from the blend to margin (c4a) changed nothing so far: the bottleneck is the policy target, not the value scale.

**The deficit is diffuse.** Handing round 1 to bmboucher's net recovers 6 of the 18 points, and no single decision type accounts for it. That fits a diffuse policy weakness everywhere, concentrated where credit horizons are longest, not a feature or encoding bug.

**PG avoids both problems.** bmboucher's learner sees about **216k games per hour, 7.4x your 29k**. It uses per-batch advantage normalization, which rescales small return differences into full-size gradients. Normalized advantages are the PG counterpart of a completed-Q target.

You already have most of the pieces. `mcts.rs` implements `qnorm`, the Gumbel root with Sequential Halving and `improved_policy`. `selfplay.rs` implements `--policy-target improved`, playout cap randomization (`--full-prob 0.5`) and `--fast-sims`. `train.py` already has a final-score auxiliary head. So the cheapest experiments are configuration changes, not new code. The plan below is ordered by expected value per day of effort. Everything in it is pure self-play; bmboucher's net is used only as an evaluation opponent.

| Priority | Action | Why | Success criterion |
|---|---|---|---|
| P0 (½ day) | Run diagnostics #2, #3, #4 and #5 on the c4a best net. Sweep sims {1, 8, 32, 200, 800} against bmboucher's net with paired seeds. Re-search 200 roots to get Q SE. Compare target entropy with prior entropy. Plot value EV by round. Audit the determinizer for oracle leaks | Tells you whether search adds anything over the raw policy, and whether Q gaps are signal | Produces the numbers that decide P1 versus P2 |
| P1 (1–2 days) | Branch c4a with `gumbel_m` = 8–16, `--policy-target improved`, 32 full sims and 8 fast sims, PCR kept, `qnorm` on interior nodes. Compare at equal wall-clock with c4a | σ(q) = (c_visit + max N)·q turns a 0.01 gap into about a 1-logit target difference. Fewer sims give roughly 6x more games per hour. MiniZero: Gumbel at n=2 ≈ AlphaZero at n=200 at equal wall-clock | Prior entropy falls below about 0.8 within 2–3 generations, and the margin against bmboucher improves past −17.6 |
| P2 (parallel, several days) | Build a PPO/REINFORCE baseline on your engine: option-scoring head, margin/20 reward, γ=1, GAE λ 0.95–1.0, advantage and value normalization, entropy swept over {0.01, 0.03, 0.05}, a critic that sees hidden hands (PerfectDou-style), latest-self plus a 20% past pool. Budget 1–3M games | The best-documented recipe for chance-heavy hidden-hand games. It tests whether throughput, rather than search, is the gap | The raw PPO policy reaches parity with bmboucher's net. If it beats c4a+search at equal wall-clock, train with PG and use search only at play time |
| P3 | Add auxiliary heads per scoring category (birds, eggs, cached, tucked, bonus cards, round goals) and an opponent-score head. Add KataGo-style policy-target pruning. Reduce Dirichlet ε, or rely on Gumbel noise | KataGo's 1.65x aux-target gain and its "sum of subevents" rule | Value EV at rounds 1–2 rises toward the ceiling from #1 |
| P4 | Check the cross-play matrix of c4a checkpoints for cycles before adding any league | A league is insurance, not a fix | Add PFSP only if significant 3-cycles appear |
| Skip | More games with the current 200-sim visit target; bigger nets; CFR, ReBeL or R-NaD; a full AlphaStar league | They don't address the flat-target mechanism, or they target properties Wingspan lacks | — |

Two caveats apply.

**Gumbel can amplify noise.** If diagnostic #3 shows the Q gaps sit inside their standard error, Gumbel will sharpen noise. In that case the lever is the value head (P3) or PG (P2), not cleverer search.

**The hybrid is untested.** No source measured whether "PPO-trained prior plus light search at play time" beats either one alone on a tabletop game. Treat it as a hypothesis worth testing once P2 reaches parity.

## Conclusion

Self-play setups are usually chosen by the prestige of a method. A better approach is to treat the decision as a signal-to-noise budget. Search converts compute into Q differences. Policy gradient converts compute into averaged returns. Whichever one produces the larger gradient signal per CPU-hour wins, and in dice-and-draw euro games that is often the method with no tree at all. AlphaZero is not wrong for such games. Its default visit-count target simply has no slack for one-point Q gaps.

Your plateau is less a mystery than a predictable outcome of a 200-simulation determinized search on a near-flat value landscape. Most of the fix is already in your codebase behind flags. The meta-lesson for `TRAINING_LESSONS.md`: before committing to an algorithm for a new game, spend one day measuring the noise floor, the search slope and target sharpness. Those three numbers would have flagged this outcome before the first generation was trained.
