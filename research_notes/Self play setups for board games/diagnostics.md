# Diagnostics and measurable game properties for choosing a self-play RL setup

Scope: cheap experiments (hours, not weeks) to run on a new game that indicate whether search-based (AlphaZero/MuZero-style), model-free (PPO/actor-critic), or game-theoretic/population methods will work better, and how to tune them.

## 1. Measuring stochasticity and value-target noise (skill vs luck)

### Takeaway
Several formal luck/skill measures exist (variance decomposition, leverage indices, "skill chain" length), but the most actionable cheap measurement for an RL practitioner is direct: replay many games from the same state with a fixed policy and fixed opponents, measure outcome/score variance, and compare it with the variance between policies of different strength. That ratio sets how many games each value target and each evaluation needs.

### Cited Findings
- Cloud & Laber, "Variance decompositions for extensive-form games": the law of total variance splits a player's reward variance into the part explained by that player's own actions, the part explained by a conceptual "chance player" (V[E(Y | A^c)]), and a remainder. — [arXiv 2009.04834](https://ar5iv.labs.arxiv.org/html/2009.04834)
- Their estimators: closed form needing O(|S|) tree traversals (small games only); a simulation-based estimator averaging terms over sampled playthroughs (needs estimates of q, v and reach probabilities); and a regression-based estimator that fits a model from a player's actions to the outcome and takes the variance of fitted values (used on ~150k DeepStack poker hands). — [arXiv 2009.04834](https://ar5iv.labs.arxiv.org/html/2009.04834)
- Result on heads-up no-limit poker: chance explains only about 0-2% of per-hand profit variance for most players. Small samples are noisy (one player at 48.5% on 76 hands). — [arXiv 2009.04834](https://ar5iv.labs.arxiv.org/html/2009.04834)
- Caveat: the chance component is not the same as "luck". In Rock-Paper-Scissors with uniform play it is 0 although outcomes look random, and it captures only marginal effects of chance, not chance-by-action interactions. The authors tentatively suggest a chance share above 50% as a sufficient indicator that outcomes are mainly chance-driven. — [arXiv 2009.04834](https://ar5iv.labs.arxiv.org/html/2009.04834)
- Elias, Garfield & Gutschera, *Characteristics of Games* (MIT Press 2012) has a chapter on luck and skill. The measure attributed to it is a "skill chain": the number of players you can line up so that each beats the next with probability above a threshold. Chess might have 10-15 links, Yahtzee 2-3. — [Ludometrics, arXiv 1811.00673](https://arxiv.org/pdf/1811.00673); book: [MIT Press / PRH](https://penguinrandomhouse.com/books/655769/characteristics-of-games-by-george-skaff-elias-richard-garfield-and-k-robert-gutschera-foreword-by-eric-zimmerman-and-peter-whitley)
- "Ludometrics: luck, and how to measure it" defines luck as complementary to the variation in effective skill within a population. It proposes an information-theoretic metric and a Bayesian metric, estimated with sparse high-dimensional regression, and applies them to sports, Chess vs Go, and Race for the Galaxy vs Seasons. Only the abstract was read, so no numbers are given here. — [arXiv 1811.00673](https://arxiv.org/abs/1811.00673)
- Silver (2025) proposes a Skill-Luck Index from -1 (pure chance) to +1 (pure skill), applied to 30 games. It reports backgammon at S≈0 and chess at +1. This is a new preprint and was not verified in depth. — [arXiv 2511.11611](https://arxiv.org/html/2511.11611v1)
- The sports-analytics form of the same idea: if luck is independent of talent, var(performance) = var(talent) + var(luck). — [Gelman blog](https://statmodeling.stat.columbia.edu/2014/06/27/quantifying-luck-vs-skill-sports/)
- A patent describes a ratio test: compare the observed variance of results with the variance expected under pure chance. A ratio R = s²/σ² ≈ 1 means pure chance. — [USPTO 8882576](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/8882576)
- KataGo: the value target is "one noisy binary result per game", so value training benefits from more games even if they are lower quality. This motivates playout cap randomization (full 600-node search on 25% of turns, 100-node fast search otherwise, with only full-search turns used as policy targets), a 1.37x speedup. — [KataGo paper, arXiv 1902.10565](https://ar5iv.arxiv.org/html/1902.10565)
- KataGo auxiliary targets: score and ownership targets together gave a 1.65x speedup (Elo 1139 without them vs 1329 with them at ~2.5G queries). Denser outcome signals cut value-target noise. — [arXiv 1902.10565](https://ar5iv.arxiv.org/html/1902.10565)

### Inferences
- Cheap protocol, minutes to an hour on CPU. Pick about 50 mid-game states from self-play. From each, run K≈50-200 rollouts with a fixed policy pair, varying only the RNG seed (deck order, dice, card draws). Measure within-state outcome variance σ²_within, then compare it with the variance of state means and with the outcome gap between a weak and a strong policy.
- Standard error of a value target from n playouts is σ_within/√n. The number of games or playouts needed to resolve a value difference Δ is about (2σ_within/Δ)². If one game's final-score SD is large relative to typical decision-level Δ (often a few points), single-game Monte-Carlo value targets are very noisy. That argues for many games, auxiliary dense targets such as final score, expected margin, or KataGo-style ownership, n-step or TD(λ) bootstrapping, and/or search-averaged targets.
- Repeat the measurement at the start state. Variance of the outcome from the initial deal under equal policies, compared with the win-rate gap between policies of known strength, gives a quick "skill chain" estimate. High luck means long benchmark matches and makes SPRT gating essential (see section 6).
- High chance with low hidden information favors stochastic search (Stochastic MuZero, or expectimax/chance nodes in MCTS) or search with determinization. Hidden information that matters strategically points toward PPO or regularized PG (see section 7).

### Gaps
- I found no published table of "outcome variance per game" for modern Euro-style board games, nor a validated threshold that maps a luck share to an algorithm choice.
- The Silver 2025 Skill-Luck Index and the full Ludometrics numbers were not read in full.

## 2. Measuring how much search helps

### Takeaway
Measure Elo against simulations per move for a single network, as an early curve and again later. Strength is roughly log-linear in visits. The gain from search, and how fast it shrinks with training, says whether MCTS compute is worth paying for at training time and at test time.

### Cited Findings
- Jones, "Scaling Scaling Laws with Board Games" (AlphaZero on Hex): train-time and test-time compute trade off. "For each additional 10x of train-time compute, about 15x of test-time compute can be eliminated", log-linearly, down to a floor of a one-node search. — [arXiv 2104.03113](https://ar5iv.arxiv.org/html/2104.03113)
- Jones: about 500 Elo per order of magnitude of training compute in the linear regime. An agent with 2x its opponent's compute wins about 2/3. Performance is sigmoid in test-time tree size, swept from 1 to 512 nodes. — [arXiv 2104.03113](https://ar5iv.arxiv.org/html/2104.03113)
- Jones, cost and settings: perfect play on 9x9 Hex in under 3 hours on one RTX 2080 Ti. About 200 models took ~500 GPU-hours to train plus ~100 GPU-hours to evaluate. Small nets (~500k params), 64-node search, cpuct≈1/16, and a 2M-sample replay buffer were enough, with no league needed. Compute fits on small boards predicted large boards well, so scaling down a game is a cheap way to forecast. — [arXiv 2104.03113](https://ar5iv.arxiv.org/html/2104.03113)
- A follow-up reports power-law scaling of Elo with compute for AlphaZero on Connect Four and Pentago. — [arXiv 2210.00849](https://arxiv.org/pdf/2210.00849v2.pdf)
- KataGo, Elo vs visits: the lines are roughly linear on a log-visit axis and similar in shape across networks. One estimate is that the network at 8 playouts is ~325 Elo above no search, and at 512 playouts ~1762 Elo above no search. — [Adversarial Policies, arXiv 2211.00241](https://arxiv.org/pdf/2211.00241)
- A different estimate: ViT-victim at 32768 visits is 1125 Elo above base-victim at 1 visit, about 75 Elo per doubling, against ~240 per doubling implied above. The networks and rating methods differ, so the slope is game- and net-dependent. — [arXiv 2406.12843](https://arxiv.org/pdf/2406.12843)
- Gumbel AlphaZero/MuZero (Danihelka et al., ICLR 2022): standard AlphaZero/MuZero can fail to improve the policy when not all root actions are visited. Gumbel MuZero gives large gains with few simulations, including 2 simulations on 19x19 Go. — [ICLR 2022 poster](https://iclr.cc/virtual/2022/poster/6418); [slides](https://www.iclr.cc/media/iclr-2022/Slides/6418.pdf)
- MiniZero confirms that Gumbel Zero methods work with as few as 2 simulations. On 2048, a Gumbel MuZero variant learned with 2 simulations while Stochastic MuZero could not. — [MiniZero, arXiv 2310.11305](https://arxiv.org/pdf/2310.11305); [2048 study, arXiv 2212.11087](https://arxiv.org/pdf/2212.11087)
- Counterpoint (unreviewed): a GitHub project claims that pure self-play PPO without MCTS beats Gumbel AlphaZero baseline networks on Othello, Hex 11x11, and Go 9x9, framing this as a comparison of training objectives. — [the-puzzler/selfplay](https://github.com/the-puzzler/selfplay)

### Inferences
- Cheap test, about 1 GPU-hour: take any decent checkpoint (even one trained briefly) and play it at {1 (raw policy), 2, 8, 32, 128, 512} sims against its own raw policy, using paired seeds. Fit Elo against log2(sims).
  - A large slope (>150-200 Elo per doubling) that persists across checkpoints means search adds a lot. Use AlphaZero/MuZero-style training, and possibly Gumbel root selection when sims are scarce.
  - A small slope (<50 Elo per doubling), or one that shrinks toward zero as training goes on, means the raw policy has nearly absorbed the search. Model-free PPO or very cheap search (Gumbel at 2-16 sims) may be more compute-efficient. In high-luck games, search value can also be swamped by outcome noise. Check the slope against the noise floor from section 1.
- Re-run the curve every few generations. Jones's 15x/10x tradeoff means growing train compute should flatten the test-time benefit. A curve that does not flatten suggests the value head is the bottleneck.

### Gaps
- No peer-reviewed head-to-head of AlphaZero vs PPO at matched compute on a stochastic, multi-player board game was found.
- No published sims-vs-Elo curves were found for high-variance games such as backgammon-like or Euro games.

## 3. Learning-curve diagnostics

### Takeaway
Track value loss against a predict-the-mean baseline (explained variance), policy entropy, KL between successive policies or update steps, PPO clip fraction, and reducible policy loss (policy loss minus target entropy). Each catches a different failure, and they cost nothing beyond logging.

### Cited Findings
- Explained variance is the standard scalar for critic quality: 1 means perfect prediction, 0 means no better than predicting the mean. With GAE λ=1 it directly measures how much the critic reduces advantage variance. — summarized in search results citing [arXiv 2608.16739](https://arxiv.org/pdf/2608.16739) (secondary; the original Andrychowicz et al. study is [arXiv 2006.05990](https://arxiv.org/abs/2006.05990))
- Andrychowicz et al. ran a large on-policy study of more than 50 design choices. A secondary summary reports that value-function normalization strongly affects performance in an environment-dependent way. — [arXiv 2006.05990](https://arxiv.org/abs/2006.05990); [summary blog](https://xlnwel.github.io/blog/reinforcement%20learning/On-Policy-Choices)
- PPO monitoring practice: policy, value, and entropy losses should not spike. Clip fraction should not be too high. KL should be estimated with ((ratio-1) - log ratio).mean(). — [37 PPO implementation details (ICLR blog track)](https://iclr-blog-track.github.io/2022/03/25/ppo-implementation-details); secondary summary [domrigby](https://domrigby.github.io/non_LLM_reinforcement_learning/37PPOImplementationDetails.html)
- Implementations often stop updates early if KL becomes too high. A very high clip fraction means samples are saturated and gradients carry little information. One paper reports clip fractions of 0.40-0.64 as a sign of substantial clipping. — [arXiv 2608.00133](https://arxiv.org/pdf/2608.00133)
- Lc0 community diagnostics: "reducible policy loss" is policy loss minus the entropy of the policy target. It removes the irreducible floor so the remaining number shows what is still learnable. Also train value accuracy and policy accuracy for spotting overfitting, and thresholded policy accuracy (the share of positions where the net puts at least x% on the target's best move). — [lczero-training fork](https://gh.r-mj.com/daniel-monroe/lczero-training); [minimal_lczero](https://github.com/Rocketknight1/minimal_lczero)
- Reevaluating PG for imperfect-information games: generic PG needs entropy regularization larger than typical single-agent settings to perform well. — [arXiv 2502.08938](https://arxiv.org/html/2502.08938v3)

### Inferences
- Value explained variance against the "predict the mean / predict the side-to-move base rate" baseline is the single most informative cheap metric for stochastic games. Compute its ceiling from section 1: if chance explains a share c of outcome variance from a given state, a perfect value head can reach at most about 1-c on Monte-Carlo targets. A value head stuck far below that ceiling is under-trained. One near the ceiling cannot improve further, so the remaining gains must come from the policy or search.
- Check root Q spread (max Q minus min Q among visited children) and visit concentration in search. If Q differences at the root are smaller than the value-target SE from section 1, search is choosing on noise. Increase sims, improve the value head, or switch to targets that tolerate noise.
- Policy entropy collapsing early alongside a near-zero KL between successive generations signals premature convergence. Add exploration (Dirichlet noise, entropy bonus) or a population (section 4).
- Dead units (the fraction of ReLUs never active over a batch) are cheap to log, but no game-RL source quantifying them was found.

### Gaps
- No authoritative Lc0 or KataGo document on official training-health dashboards was found. The Lc0 sources are community forks.
- No source was found for "Q spread at root" or dead units as standard diagnostics. These are listed as inferences only.

## 4. Transitivity, cycling, and exploitability

### Takeaway
Round-robin your checkpoints, plus a few scripted or alternative agents, into a payoff matrix. Count 3-cycles, compare Elo fit against Nash averaging, and if possible train a best-response exploiter against the current agent. Strong cycling or high exploitability means you need population, league, or PSRO-style training and Nash-based evaluation, not plain latest-vs-latest self-play.

### Cited Findings
- "Real World Games Look Like Spinning Tops": strategy spaces have a transitive axis (strength) and a radial non-transitive axis that is widest at mid-strength. — [arXiv 2004.09468](https://ar5iv.arxiv.org/html/2004.09468); [NeurIPS 2020](https://proceedings.neurips.cc/paper/2020/hash/ca172e964907a97d5ebd876bfdd4adbd-Abstract.html)
- Their procedure: sample about 1000 strategies (alpha-beta at depths 0-9, MaxMin variants that deliberately lose, MCTS at 10/100/1000 sims). Each pair plays two games with seats swapped. Build a symmetrized payoff matrix P' = (P - Pᵀ)/(2 max|P|). Count 3-cycles via diag(A³), where A_ij = 1 if P_ij > 0. Do Nash clustering by repeatedly taking the support of the max-entropy Nash and removing it. — [arXiv 2004.09468](https://ar5iv.arxiv.org/html/2004.09468)
- Population size: small populations cycle in all games tested. Above a critical size, fictitious-play-style training converges to the strongest strategies, and the needed population is at least the size of the Nash cluster at the current layer. Stronger priors (search, imitation) put agents higher on the top, where less diversity is needed. — [arXiv 2004.09468](https://ar5iv.arxiv.org/html/2004.09468)
- Critique: reviewers noted that the long-cycle result may hold for essentially arbitrary random extensive-form games. — [NeurIPS reviews](https://proceedings.neurips.cc/paper/2020/file/ca172e964907a97d5ebd876bfdd4adbd-Review.html)
- Non-transitivity measured on over a billion human chess games (Lichess/FICS) matches the spinning-top shape. — [Measuring the Non-Transitivity in Chess](https://ar5iv.labs.arxiv.org/html/2110.11737)
- Balduzzi et al., "Re-evaluating Evaluation": Elo assumes transitivity, so it is unreliable for cyclic matchups and can be inflated by adding copies of agents a player beats. They propose multidimensional Elo (mElo) and Nash averaging, which uses the max-entropy Nash of the meta-game and is invariant to redundant agents. — [arXiv 1806.02643](https://ar5iv.labs.arxiv.org/html/1806.02643)
- Timbers et al., "Approximate exploitability" (IJCAI 2022): exact exploitability needs a full tree search. They learn an approximate best response with search plus RL (ISMCTS-BR), which recovers exploitability on small games and learns to exploit strong agents, including an AlphaZero agent, in chess, Go, and HUNL poker. — [arXiv 2004.09677](https://arxiv.org/abs/2004.09677); [IJCAI 2022](https://ijcai.org/proceedings/2022/484)
- Reevaluating PG: head-to-head results can mislead under intransitivity, so report exact exploitability where computable. Their exp-a-spiel tool computes it in under 2 minutes on commodity hardware for games with millions of infostates. — [arXiv 2502.08938](https://arxiv.org/html/2502.08938v3)

### Inferences
- Cheap protocol: about 10-20 checkpoints across training in a round robin of ~100-400 paired games per pair (hours on CPU for a fast engine). Compute: (a) the residual of a Bradley-Terry/Elo fit, since large residuals mean non-transitivity; (b) the number of 3-cycles that are significant at the 95% level; (c) the Nash-averaging support size. If later checkpoints beat earlier ones monotonically and Elo fits well, plain self-play is enough.
- Exploiter test, medium cost: freeze the current agent and train a fresh agent (same algorithm, a fraction of the original budget) only against it. If the exploiter quickly reaches a large win rate against an agent that beats all its ancestors, the policy is narrow. Add a league, PFSP, or historical-opponent sampling.
- For 3+ player games, exploitability is not well defined. A practical proxy is the win rate or margin of a best-response agent against a field of frozen copies.

### Gaps
- No published cycling measurements were found for multi-player Euro-style games.

## 5. Credit-assignment horizon

### Takeaway
No standard published metric was found. Practical proxies: decisions per game; how well the value head predicts the outcome as a function of turn (an explained-variance-by-turn curve); and intervention experiments, where a strong reference agent plays the first k turns and a weak one the rest, or the reverse.

### Cited Findings
- Cloud & Laber's per-player term V[E(Y | A^i)] can be estimated by regression from a player's actions to the outcome. Restricting the regressors to actions before turn t gives a natural "how much do early decisions explain" curve. — [arXiv 2009.04834](https://ar5iv.labs.arxiv.org/html/2009.04834)
- KataGo's auxiliary ownership and score targets (1.65x speedup) are an example of shortening effective credit horizons with intermediate, denser targets. — [arXiv 1902.10565](https://ar5iv.arxiv.org/html/1902.10565)

### Inferences
- Measure value explained variance as a function of turn index. If R² stays near 0 until late in the game, rewards are effectively delayed. That favors search, where lookahead propagates value, and TD/bootstrapped targets over plain Monte-Carlo PPO returns with γ<1.
- Swap test (hours): for k in {0, 25%, 50%, 75%, 100%} of turns, let the strong agent play turns 1..k and the weak agent the rest, then the reverse, with common random seeds. The curve of win rate or margin against k shows where in the game decisions matter. If early turns barely matter, a short-horizon learner works. If early-turn swaps dominate, invest in long-horizon credit assignment (search, γ≈1, λ high).
- Count decisions per game and the branching factor. Long games with many low-impact decisions make PPO's GAE λ/γ choice critical and make MCTS sims per move expensive.

### Gaps
- No paper was found that formally defines a credit-assignment horizon metric for board games. The intervention or swap test is a recommendation, not a cited standard.

## 6. Benchmarking practice

### Takeaway
Use paired, mirrored games with common random numbers: same seed, seats swapped. Analyze them as pairs (pentanomial statistics), gate with SPRT, and report Elo or margin with confidence intervals. Pairing removes much of the opening or chance variance, and SPRT stops early once a result is clear.

### Cited Findings
- Stockfish Fishtest runs games in pairs (each engine plays both colors of an opening) and scores each pair as 0, ½, 1, 3/2, or 2. The pentanomial model "leads to a substantial saving of testing resources compared to the trinomial model." The gap between pentanomial and trinomial variance estimates the RMS opening bias. — [Fishtest Mathematics](https://official-stockfish.github.io/docs/fishtest-wiki/Fishtest-Mathematics.html)
- Fishtest uses GSPRT, which replaces unknown nuisance parameters in H0 and H1 with maximum-likelihood estimates. — [Fishtest Mathematics](https://official-stockfish.github.io/docs/fishtest-wiki/Fishtest-Mathematics.html); [Fishtest FAQ (wiki mirror)](https://github-wiki-see.page/m/xoto10/fishtest/wiki/Fishtest-faq)
- SPRT does not estimate the Elo difference. It only decides between elo0 and elo1. Typical settings: elo0=0, elo1=5, α=β=0.05. One example: 13.87 ± 7.58 Elo at 95% from 4,186 games. — [Engine testing guide: SPRT](https://dannyhammer.github.io/engine-testing-guide/sprt.html)
- Lc0 2018 discussion: with low draw rates, 500 games give a standard error of about ±50 Elo, not enough to detect a -20 Elo regression. — [lczero group](https://groups.google.com/g/lczero/c/vRGdUUXVM5E/m/qMIqeuQsBwAJ)
- The opening set changes measured results: the same Lc0 net scored about +33, +40, and -15 Elo over 500 games each with different opening books. — [TalkChess](https://talkchess.com/viewtopic.php?p=783387)
- KataGo vs ELF example with CIs: 239/400 wins gave +69 ± 36 Elo. 400 games resolve only about ±36 Elo. — [arXiv 1902.10565](https://ar5iv.arxiv.org/html/1902.10565)
- Jones evaluated at about 1k matches per GPU per second with batched small nets, so large evaluation sample sizes are cheap for small games. — [arXiv 2104.03113](https://ar5iv.arxiv.org/html/2104.03113)

### Inferences
- For stochastic games, the "opening book" equivalent is the RNG seed. Play each seed twice with seats or roles swapped and the same deck or dice stream (common random numbers), and analyze the per-pair score difference. Its variance sets the games needed: n ≈ (z·SD_pair / Δ)². Measure SD_pair once with two copies of the same agent, which gives the noise floor and checks that pairing is implemented correctly (the mean difference should be about 0).
- For point-scoring games, report mean margin with a CI over pairs, not only win rate. Margin carries more information per game, which helps in high-luck games where win/loss is noisy.
- Keep a fixed-opponent ladder (frozen checkpoints plus scripted or external bots) and use SPRT gating for promotion. Do not judge progress by latest-vs-previous alone (see section 4 on intransitivity).

### Gaps
- No published source quantifies the variance reduction from common-random-number pairing in card or dice games specifically. Chess pentanomial savings are documented only qualitatively here.

## 7. Published guidance on choosing an RL algorithm for a game

### Takeaway
No authoritative decision guide exists. Evidence is scattered: search methods dominate perfect-information deterministic games; tuned generic PG (PPO/MMD) matches or beats NFSP, PSRO, and CFR-style deep methods on mid-size imperfect-information games; and population methods are justified by measured non-transitivity.

### Cited Findings
- Rudolph et al., "Reevaluating Policy Gradient Methods for Imperfect-Information Games": across 5 games (Liar's Dice, Phantom Tic-Tac-Toe, Dark Hex variants), about 7,000 runs, and 345k CPU-hours, NFSP, PSRO, and ESCHER did not beat tuned PPO, PPG, or MMD. ESCHER was uniformly noncompetitive, and NFSP and R-NaD sometimes came close. Recommendations: large entropy regularization; median exploitability across seeds for model selection; training past 10M steps. — [arXiv 2502.08938](https://arxiv.org/html/2502.08938v3)
- OpenSpiel lists NFSP, PSRO, Rectified Nash Response, CFR variants, exploitability and best-response tools, but gives no selection guidance. — [OpenSpiel algorithms](https://openspiel.readthedocs.io/en/latest/algorithms.html); [OpenSpiel paper](https://ar5iv.labs.arxiv.org/html/1908.09453)
- Big 2 (imperfect-information card game): value-based methods learned useful policies but did not match PPO within the same training horizon. — [arXiv 2605.28863](https://arxiv.org/pdf/2605.28863)
- AlphaZero-style learning slows dramatically as Nim board size grows. Some impartial or parity-like games are hard for neural value and policy learning. — [arXiv 2205.12787](https://arxiv.org/html/2205.12787v4)
- MiniZero compares AlphaZero and MuZero (plus Gumbel variants) on Go, Othello, and Atari. — [arXiv 2310.11305](https://arxiv.org/pdf/2310.11305)
- Browne et al.'s 2012 MCTS survey describes MCTS as aheuristic (needs only the rules), anytime, and asymmetric, which suits large, highly branched trees with little domain knowledge. — [Browne et al. 2012 PDF](https://turing.iimas.unam.mx/~luis/cursos/IA2022-1/lecturas/SurveyMCTS.pdf); [Świechowski et al. 2021 review](https://ar5iv.labs.arxiv.org/html/2103.04931)
- A 2024 paper characterises MCTS performance by game features, from abstract ones (is the game stochastic?) to specific ones. Findings were not read. — [arXiv 2406.09242](https://arxiv.org/abs/2406.09242v1)

### Inferences
Suggested decision table (synthesis, not a published guide):

| Measurement (cheap) | Result | Implication |
|---|---|---|
| Elo vs log(sims), section 2 | steep (>150 Elo/doubling), persists | AlphaZero/MuZero; Gumbel if sims < ~16 |
| Elo vs log(sims) | flat or vanishing | PPO or minimal search; spend compute on games, not sims |
| Chance share / within-state outcome SD, section 1 | high | many games per update; dense or aux targets (score, margin); stochastic-aware search; long SPRT matches |
| Hidden info + exploiter wins easily, section 4 | yes | regularized PG (PPO/MMD, high entropy), population or league; evaluate by (approximate) exploitability |
| Round-robin cycles / Elo-fit residual, section 4 | significant | historical-opponent sampling, PFSP/league, Nash averaging for eval |
| Value EV by turn, section 5 | ~0 until late | search plus bootstrapped targets; γ≈1, high λ |
| Value EV vs luck ceiling, section 3 | at ceiling | stop investing in value; improve policy or search |

### Gaps
- No peer-reviewed controlled comparison of search vs model-free vs population methods across games with systematically varied luck, hidden information, and player count was found.
- The Browne survey's detailed game-property discussion was not extracted.
