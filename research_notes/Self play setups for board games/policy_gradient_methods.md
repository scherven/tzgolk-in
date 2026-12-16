# Policy-gradient / PPO / actor-critic self-play in stochastic, hidden-information games

Scope note: I read primary sources directly for DouZero (full PDF), Big 2 PPO (Charlesworth 2018, full PDF), MAPPO/"Surprising effectiveness of PPO" (full HTML), "Reevaluating Policy Gradient Methods for Imperfect-Information Games" (full HTML), and the bmboucher/wingspan README plus docs/TRAINING.md. For OpenAI Five, Suphx, the Big 2 2026 paper and PerfectDou I only saw abstracts or search snippets, so I have fewer numbers for them. Items marked **[unverified recollection]** come from memory and were not confirmed this session. The report writer should either drop them or verify them first.

## Case studies: setups, scale, results

### Takeaway
Model-free self-play with no search at play time has reached top-human or best-bot strength in several card games with hidden information and chance: Big 2 (PPO), DouDizhu (Deep Monte-Carlo, then PPO in PerfectDou), Mahjong (Suphx) and Dota 2 (PPO). It has done this on modest compute when the simulator is fast. Board games with heavy engine-building and multi-step turns (Catan, Wingspan) have much weaker public evidence. Hobby PPO agents beat random play and heuristics, but none I found reliably beats strong humans.

### Cited Findings

**Big 2 (Charlesworth 2018, PPO, 4 players)**
- Method: actor-critic PPO with GAE, pure self-play. Four copies of the *current* network play each other, with no opponent sampling or past-self pool: "the neural networks were always playing the most recent copies of themselves throughout the entire duration of training." — [Charlesworth, arXiv:1808.10442](https://arxiv.org/pdf/1808.10442)
- Scale: 150M total steps, 156,250 updates, about 3M games. Training ran on one PC with 4 cores and a GPU and took about 2 days. — [arXiv:1808.10442](https://arxiv.org/pdf/1808.10442)
- Hyperparameters: N=48 parallel games × T=20 steps (batch 960), γ=0.995, λ=0.95, minibatch M=240, K=4 epochs, value coefficient 0.5, entropy coefficient 0.02. Learning rate 2.5e-4 and clip ε=0.2 were both linearly annealed to 0. The author says the hyperparameters were not tuned at all ("we did not have to play around with any of these"), which he takes as evidence that PPO is robust. — [arXiv:1808.10442](https://arxiv.org/pdf/1808.10442)
- Action space: all 1,695 possible moves are enumerated (1287+330+31+33+13+1). The output is a fixed 1,695-unit linear layer, and a 0/1 availability vector masks it to legal moves. Network: a shared 512-unit ReLU layer, then two 256-unit heads (policy and value). — [arXiv:1808.10442](https://arxiv.org/pdf/1808.10442)
- Reward is a zero-sum card-count margin. The winner gets the sum of the cards the others hold; each loser gets minus its own remaining cards (e.g. {22, −5, −7, −10}). The author says this gives "reasonable motivation to play to win." — [arXiv:1808.10442](https://arxiv.org/pdf/1808.10442)
- Result: seven human players had a combined average score of −0.96 ± 0.38 per game against three copies of the network, and only one human finished positive. The sample was small. Gains against earlier selves were still rising when training stopped ("if left to train for longer the performance would continue to improve"). — [arXiv:1808.10442](https://arxiv.org/pdf/1808.10442)
- A 2026 follow-up on Big 2 ran controlled comparisons under a shared environment and budget. PPO outperformed Monte-Carlo Q approximation, SARSA and Q-learning. Moderate entropy regularization helped by keeping the policy from becoming too deterministic. Current-policy self-play was a stronger finite-budget curriculum than checkpoint self-play or fixed-opponent training. I only saw the abstract, so I have no numbers. — [arXiv:2605.28863](https://arxiv.org/abs/2605.28863)

**DouDizhu: DouZero (ICML 2021, Deep Monte-Carlo, not policy gradient)**
- Method: Deep Monte-Carlo (DMC). A Q-network takes state and action features (cards encoded as matrices) and regresses with MSE onto Monte-Carlo returns. Exploration is epsilon-greedy. There is no search. — [Zha et al., arXiv:2106.06135](https://arxiv.org/pdf/2106.06135)
- Why not policy gradient: a "classifier-like" policy head scales linearly with the number of actions and "cannot use the action features to reason about previously unseen actions." DouDizhu has up to 10^4 possible actions. The authors tried an actor-critic with a Q-network critic in preliminary experiments and found it "not very effective" (their Fig. 7). — [arXiv:2106.06135](https://arxiv.org/pdf/2106.06135)
- Prior work they cite: DQN and A3C were "shown to have less than 20% winning percentage against simple rule-based agents even with twenty days of training." — [arXiv:2106.06135](https://arxiv.org/pdf/2106.06135)
- Why Monte-Carlo targets over bootstrapping: the reward is sparse and the horizon long. Monte-Carlo is unbiased and its convergence "is not impacted by the episode length." The variance is "greatly outweighed by the scalability," since rollouts are cheap enough for thousands of samples per second. — [arXiv:2106.06135](https://arxiv.org/pdf/2106.06135)
- Compute: one server with 48 cores and four 1080Ti GPUs (45 actors on 3 GPUs, the learner on the 4th). DouZero beat the supervised agents within 2 days and surpassed DeltaDou within 10 days. The final model trained for 30 days. It ranked #1 of 344 bots on Botzone. — [arXiv:2106.06135](https://arxiv.org/pdf/2106.06135)
- Comparison with search: DeltaDou is AlphaZero-like, with MCTS, Bayesian inference of hidden hands and a pre-trained kicker network. It "takes more than two months to train" even with supervised initialization. Search-free DouZero beat it on WP and ADP. — [arXiv:2106.06135](https://arxiv.org/pdf/2106.06135)
- Reward choice changes playing style. Training on WP (win/loss ±1) and on ADP (point difference) "encourage different styles of strategies." Each objective's agent scores slightly better on its own metric. — [arXiv:2106.06135](https://arxiv.org/pdf/2106.06135)

**DouDizhu: PerfectDou (NeurIPS 2022, PPO + GAE)**
- Method: PPO with GAE in distributed self-play, using "perfect-training-imperfect-execution." The critic or value side sees perfect information (all hands) during training, while the policy acts on imperfect information. The authors say it beats all existing DouDizhu AIs, including DouZero, in a 10k-deck tournament and is "the most training efficient." — [arXiv:2203.16406](https://arxiv.org/abs/2203.16406); [NeurIPS 2022 poster](https://neurips.cc/virtual/2022/poster/55314)
- Conflicting evidence: the official repo's round-robin table shows PerfectDou at 47.92% against DouZero-ResNet and 54.72% against DouZero-ADP. Only the model and evaluation code were released; the training code was withheld "due to business conflict." — [github.com/godmoves/perfectdou](https://github.com/godmoves/perfectdou)

**Mahjong: Suphx (Microsoft, 2020)**
- Deep RL plus three techniques: global reward prediction, oracle guiding (training starts with access to hidden information, which is then phased out) and run-time policy adaptation. Its stable rank is "above 99.99% of all the officially ranked human players" on Tenhou. — [Li et al., arXiv:2003.13590](https://arxiv.org/abs/2003.13590)
- **[unverified recollection]** The policy is first trained by supervised learning on human logs, then refined with a policy-gradient method using importance sampling and entropy regularization. Global reward prediction exists because one Mahjong game spans 8+ rounds and per-round rewards misattribute credit.

**Dota 2: OpenAI Five**
- About 10 months of continual training. Batches of "approximately 2 million frames every 2 seconds." Defeated world champion Team OG on April 13, 2019. — [OpenAI, arXiv:1912.06680](https://arxiv.org/abs/1912.06680)
- **[unverified recollection, check the paper body]** PPO with GAE. 80% of games against the current self and 20% against past versions, with past versions sampled by a quality score. Shaped rewards with team-spirit blending. "Surgery" carried over weights when the architecture changed. Thousands of GPUs and on the order of 10^5 CPU cores.

**Hanabi (cooperative, hidden information): MAPPO and IPPO**
- Full-scale Hanabi, average/best score, at most 10B environment steps for every method:

  | Players | MAPPO | IPPO | SAD | VDN |
  |---|---|---|---|---|
  | 2 | 23.89 / 24.23 | 24.00 / 24.19 | 23.87 / 24.01 | 23.83 / 23.96 |
  | 3 | 23.77 / 24.01 | 23.25 / 23.87 | 23.69 / 23.93 | 23.71 / 23.99 |
  | 4 | 23.57 / 23.71 | 22.52 / 23.06 | 23.27 / 23.81 | 23.03 / 23.79 |
  | 5 | 23.04 / 23.16 | 20.75 / 22.54 | 22.06 / 23.01 | 21.28 / 21.80 |

  MAPPO matches or beats the off-policy SAD (Q-learning based). IPPO falls behind as the player count grows, which the authors attribute to MAPPO's centralized critic. — [Yu et al., arXiv:2103.01955](https://arxiv.org/html/2103.01955v4)
- SAD and OBL are Q-learning methods with recurrent nets, not policy gradient. I did not fetch them this session.

**Imperfect-information benchmark: Rudolph et al. 2025, "Reevaluating Policy Gradient Methods for Imperfect-Information Games"**
- About 5,600 runs and more than 278k CPU-hours on four games: 3x3 Dark Hex, Phantom Tic-Tac-Toe and their "abrupt" variants, each with roughly 10^10 states. Generic policy-gradient methods (PPO, PPG, MMD) had the lowest exploitability. NFSP, PSRO, ESCHER (CFR-based) and R-NaD "failed to outperform" them. PSRO was largely noncompetitive and ESCHER uniformly so. — [arXiv:2502.08938](https://arxiv.org/html/2502.08938v2)
- The best exploitability came with entropy coefficients of 0.05–0.2, well above the usual PPO library defaults of 0–0.01. Entropy was among the most influential hyperparameters. — [arXiv:2502.08938](https://arxiv.org/html/2502.08938v2)

**Stratego: DeepNash**
- **[unverified recollection]** R-NaD (Regularized Nash Dynamics) is a model-free, policy-gradient-like method with reward regularization toward a reference policy, which removes the cycling of plain self-play. No search at play time. Reached a top-3 all-time ranking on Gravon (Perolat et al., Science 2022). The Rudolph et al. paper above found R-NaD usually underperformed tuned PPO on small games. — [arXiv:2502.08938](https://arxiv.org/html/2502.08938v2)

**Lux AI (Kaggle RTS-like)**
- Rules-based agents won Halite, Kore and Lux AI Season 2. Lux Season 1 had a PPO-based pixel-to-pixel entry described in an arXiv paper. — [arXiv:2402.08112 survey](https://www.arxiv.org/pdf/2402.08112); [arXiv:2301.01609](https://arxiv.org/pdf/2301.01609v2.pdf)
- The best RL solution in Lux S2 used a "DoubleCone(4,6,4)" network, and sgoodfriend's PPO reimplementation has public W&B reports on action masking and multi-reward training. Sources disagree on its exact placing. — [W&B Lux S2 training](https://wandb.ai/sgoodfriend/rl-algo-impls-benchmarks/reports/Lux-AI-Season-2-Training--Vmlldzo0MTc4NDQz); [W&B action masking](https://wandb.ai/sgoodfriend/rl-algo-impls-benchmarks/reports/Lux-S2-Action-Masking-and-Prevention--Vmlldzo0MzEwMDQw)

**Catan**
- PPO hobby and academic projects (UMD "Learning to Settle," settlers-rl) learn reasonable play and beat random agents, but did not reach superhuman level. One write-up blames non-stationary multiplayer dynamics. — [Learning to Settle](https://aniaggarwal.github.io/catan-rl); [settlers-rl](https://settlers-rl.github.io)
- arXiv:2008.07079 uses policy gradient with self-play and a cross-dimensional network, compared against JSettlers. I did not verify its win rates. — [arXiv:2008.07079](https://arxiv.org/pdf/2008.07079)
- PyTAG wraps the TAG tabletop framework (which includes many modern board games) for multi-agent RL and uses PPO self-play. — [arXiv:2405.18123](https://arxiv.org/pdf/2405.18123)

**Wingspan: bmboucher/wingspan (the 2p net already used in this repo's xbridge)**
- The default algorithm is **REINFORCE with a learned value baseline and per-batch advantage normalization**. PPO (`ppo_clip_eps=0.2`, `ppo_reuse_epochs=4`) and GAE (`gae_lambda=0.95`) are opt-in. There is no MCTS; the doc says "Revisit AlphaZero only if PPO self-play plateaus below your strength target." — [docs/TRAINING.md](https://github.com/bmboucher/wingspan/blob/main/docs/TRAINING.md)
- Value and reward target: `terminal_margin`, meaning own VP minus the best other seat's VP (optional end bonus), scaled by `score_norm`. Other settings: entropy 0.01 (example annealing 0.05→0.01; 0.05–0.1 suggested if the policy collapses early), value coefficient 0.5, gradient clip 5.0, 64–256 games per iteration with minibatches of about 4k steps. Opponents: all seats share one network; evaluation uses a random agent first, then a single frozen "advancing" copy. A multi-checkpoint league is listed as an open item. — [docs/TRAINING.md](https://github.com/bmboucher/wingspan/blob/main/docs/TRAINING.md); [README](https://github.com/bmboucher/wingspan)
- Compute: RTX 4080 and a 12-core CPU, 935,629 parameters, about 163 ms per self-play game on CPU, projected (not measured) at about 5 hours per 1M games with 10 workers. No Elo or total game count is published. — [docs/TRAINING.md](https://github.com/bmboucher/wingspan/blob/main/docs/TRAINING.md)
- Action decomposition: a "decision/choice taxonomy." Each sub-decision is a separate policy step with a choice encoder that scores legal options, documented in docs/DECISIONS.md (not read). — [README](https://github.com/bmboucher/wingspan)

### Inferences
- The success cases share four traits: (a) a fast simulator giving millions of games on one machine (Big 2: 3M games in 2 days; DouZero: days on 48 cores); (b) a finite, enumerable or feature-encodable action set with legality masking; (c) a terminal margin or win reward with no heavy shaping; (d) mostly latest-self play, which worked in Big 2 and DouZero without a league.
- The DouZero argument is about action generalization, not about policy gradient vs. search. It suggests that scoring each legal option from its features (as bmboucher's choice encoder does) beats a fixed-size logit head when the action set is large and combinatorial.
- Perfect-information critics (PerfectDou, Suphx oracle guiding, MAPPO centralized critic) are a recurring, cheap win for hidden-information games trained with actor-critic.

### Gaps
- Splendor, Dominion, 7 Wonders, Terraforming Mars, Ticket to Ride, Legends of Code and Magic, Hearthstone: I did not reach these within the tool budget. I have no verified numbers.
- OpenAI Five internals (PPO details, 80/20 opponent mix, compute) and Suphx training details came from abstracts only. They need checking against the paper bodies.
- SAD and OBL (Hanabi) were not fetched.
- PerfectDou training compute and frame counts: not seen.

## Practical PPO details for turn-based games

### Takeaway
The consistent recipe across sources has five parts:
- Mask illegal actions in the logits.
- Use GAE with λ≈0.95 and γ close to 1.
- Use a few epochs per batch (about 4) with clip ε≤0.2.
- Normalize values and advantages.
- Use a meaningful entropy bonus, often larger than library defaults.

Big 2 converged usefully in about 3M games with untuned defaults.

### Cited Findings
- Masking: Big 2 multiplies the fixed 1,695-way output by a legal-move vector. — [arXiv:1808.10442](https://arxiv.org/pdf/1808.10442)
- Lux S2 PPO work treats action masking and "prevention" of invalid actions as an important lever. — [W&B report](https://wandb.ai/sgoodfriend/rl-algo-impls-benchmarks/reports/Lux-S2-Action-Masking-and-Prevention--Vmlldzo0MzEwMDQw)
- Option-scoring vs. fixed head: DouZero feeds action features into the network so it can generalize to rare actions; a classifier-like policy head cannot. — [arXiv:2106.06135](https://arxiv.org/pdf/2106.06135)
- Multi-step decomposition: bmboucher's Wingspan agent splits each turn into typed sub-decisions with a choice encoder over legal options. — [README](https://github.com/bmboucher/wingspan)
- GAE and γ: Big 2 used γ=0.995, λ=0.95. bmboucher defaults to `gae_lambda=0.95` when GAE is enabled. — [arXiv:1808.10442](https://arxiv.org/pdf/1808.10442); [TRAINING.md](https://github.com/bmboucher/wingspan/blob/main/docs/TRAINING.md)
- Long games without bootstrapping: DouZero argues that Monte-Carlo (λ=1) targets avoid slow credit propagation over long sparse-reward games. — [arXiv:2106.06135](https://arxiv.org/pdf/2106.06135)
- Entropy coefficient settings across projects:
  - Big 2: 0.02. — [arXiv:1808.10442](https://arxiv.org/pdf/1808.10442)
  - MAPPO on Hanabi: swept 0.01 and 0.015, used 0.015. — [arXiv:2103.01955](https://arxiv.org/html/2103.01955v4)
  - Imperfect-information benchmark: 0.05–0.2 was best. — [arXiv:2502.08938](https://arxiv.org/html/2502.08938v2)
  - bmboucher: 0.01, with 0.05–0.1 if the policy collapses early. — [TRAINING.md](https://github.com/bmboucher/wingspan/blob/main/docs/TRAINING.md)
- MAPPO's five recommendations — [arXiv:2103.01955](https://arxiv.org/html/2103.01955v4):
  - Always use value normalization.
  - Give the critic both global and agent-specific features.
  - Use at most 10 epochs on hard tasks (15 on easy ones), with 1–2 minibatches.
  - Keep clip ε<0.2; 0.05 was stable.
  - Use a large batch first, then tune down for sample efficiency.
- Batch sizes in practice:
  - Big 2: 960 steps per update, which is small. The author contrasts it with the "hundreds-of-thousands" used by Bansal et al. — [arXiv:1808.10442](https://arxiv.org/pdf/1808.10442)
  - OpenAI Five: about 2M frames per batch. — [arXiv:1912.06680](https://arxiv.org/abs/1912.06680)
  - bmboucher: 64–256 games per iteration. — [TRAINING.md](https://github.com/bmboucher/wingspan/blob/main/docs/TRAINING.md)
- Reward:
  - Big 2 used a zero-sum card-count margin. — [arXiv:1808.10442](https://arxiv.org/pdf/1808.10442)
  - DouZero found WP and ADP objectives produce different styles. — [arXiv:2106.06135](https://arxiv.org/pdf/2106.06135)
  - bmboucher uses margin vs. the best opponent, in VP. — [TRAINING.md](https://github.com/bmboucher/wingspan/blob/main/docs/TRAINING.md)
- Opponents: Charlesworth's Big 2 paper and the 2026 Big 2 paper both report that latest-self play worked (Charlesworth) or beat checkpoint pools and fixed opponents (the 2026 paper). — [arXiv:1808.10442](https://arxiv.org/pdf/1808.10442); [arXiv:2605.28863](https://arxiv.org/abs/2605.28863)
- Games to converge: Big 2 took about 3M games (150M steps) and was still improving. — [arXiv:1808.10442](https://arxiv.org/pdf/1808.10442)
- DouZero took 2 days to beat supervised agents, 10 days to beat DeltaDou and trained for 30 days in total. — [arXiv:2106.06135](https://arxiv.org/pdf/2106.06135)

### Inferences
- For a point-scoring game like Wingspan, a margin reward matches what Big 2 and bmboucher do. DouZero's WP/ADP split shows the choice changes style, so evaluate with the metric you actually care about.
- "PPO is robust to hyperparameters" (Charlesworth) is a single anecdote. The 5,600-run benchmark shows the entropy coefficient matters a lot, so sweep it.

### Gaps
- The "37 implementation details of PPO" ICLR blog post (Huang et al. 2022, iclr-blog-track.github.io) was not fetched. It is the standard reference for advantage normalization, orthogonal init, learning-rate annealing, value clipping and similar details.
- No source gave a principled rule for GAE λ in games with 100+ decisions per episode. The values seen are all 0.95 or Monte-Carlo.

## Policy gradient vs. AlphaZero-style search in stochastic games

### Takeaway
No rigorous head-to-head on the same stochastic board game turned up. The strongest indirect evidence favoring model-free self-play is DouZero: search-free DMC beat the MCTS-based DeltaDou with far less training. The 2025 benchmark adds that tuned PPO beats NFSP, PSRO, CFR-based and R-NaD methods on small imperfect-information games. Evidence the other way is weak: a Stanford class project where MCTS beat PPO 65% on a deterministic game.

### Cited Findings
- DouZero (no search) beat DeltaDou (AlphaZero-like MCTS with Bayesian hand inference). DeltaDou needed more than 2 months of training plus supervised initialization; DouZero took about 10 days on a single 4-GPU server. — [arXiv:2106.06135](https://arxiv.org/pdf/2106.06135)
- The paper's stated reasons are that search with hidden information needs expensive belief inference, and cheap parallel rollouts outweigh Monte-Carlo variance. — [arXiv:2106.06135](https://arxiv.org/pdf/2106.06135)
- Big 2 reached human-beating play "without searching a tree of future game states" on one PC in 2 days. — [arXiv:1808.10442](https://arxiv.org/abs/1808.10442)
- Tuned generic policy gradient (PPO, PPG, MMD) reached lower exploitability than NFSP, PSRO, ESCHER and R-NaD across 5,600 runs. — [arXiv:2502.08938](https://arxiv.org/html/2502.08938v2)
- Against PPO: a Stanford CS224R project found an MCTS agent with a small policy-value net beat a PPO agent in 65% of games. The game was deterministic and the sample small. — [CS224R report](https://cs224r.stanford.edu/projects/pdfs/224R_Project_Report.pdf)
- An unreviewed project claims search-free PPO raw policies beat Gumbel-AlphaZero raw policies with the same architecture on Othello, Hex 11 and Go 9x9. This compares training objectives only, not strength with search. — [github.com/the-puzzler/selfplay](https://github.com/the-puzzler/selfplay)
- The Wingspan author's stance is PPO first, "Revisit AlphaZero only if PPO self-play plateaus." — [TRAINING.md](https://github.com/bmboucher/wingspan/blob/main/docs/TRAINING.md)

### Inferences
- These are reasoned inferences, not tested results:
  - In high-chance games, MCTS needs chance nodes or determinization plus an accurate value function at the leaves. Each simulation costs a network call, so self-play throughput drops by roughly the simulation count (e.g. 100–800×).
  - PG gets one network call per decision and averages over chance through sheer game volume.
  - Search pays off most where tactics are sharp and the value function is good. That is less true in dice- or card-draw-dominated games.
- The "games" in DouZero/DeltaDou differ in engineering (kicker networks, inference), so the comparison is not a clean ablation.

### Gaps
- No peer-reviewed controlled comparison of PPO vs. AlphaZero/Gumbel-MuZero on the same stochastic tabletop game, with equal compute, was found. Backgammon (TD-Gammon) and Pgx benchmarks were not checked.
- I found no paper measuring how PG plus play-time search (e.g. adding a light search on top of a PPO policy) compares with either alone on a tabletop game.

## Known pitfalls

### Takeaway
The documented pitfalls are:
- Entropy collapse and premature determinism.
- Non-stationary multiplayer dynamics that stall progress (Catan).
- Strategy cycling, which needs past-self pools or regularization (OpenAI Five, DeepNash).
- Poor generalization of fixed action heads in huge combinatorial action spaces (DouZero).
- Divergence from loss and reward scale (bmboucher's setup run).

The evidence on whether pools beat latest-self play is mixed. For card games, two Big 2 papers favor latest-self.

### Cited Findings
- Entropy: moderate entropy regularization stops PPO becoming "overly deterministic" in Big 2. — [arXiv:2605.28863](https://arxiv.org/abs/2605.28863)
- The best entropy coefficients sit far above defaults, and entropy is among the most influential hyperparameters. — [arXiv:2502.08938](https://arxiv.org/html/2502.08938v2)
- bmboucher raises entropy to 0.05–0.1 if the setup policy collapses early. — [TRAINING.md](https://github.com/bmboucher/wingspan/blob/main/docs/TRAINING.md)
- Non-stationarity: a Catan PPO agent became "more efficient" but did not turn that into wins against strong opponents, which the write-up blames on evolving multiplayer opponents. — [Learning to Settle](https://aniaggarwal.github.io/catan-rl)
- Action-space generalization: DQN and A3C got under 20% win rate against simple rules after 20 days in DouDizhu. — [arXiv:2106.06135](https://arxiv.org/pdf/2106.06135)
- Instability and scale: bmboucher's setup-model run "diverged to a loss of −149." The value target is divided by `score_norm`. — [TRAINING.md](https://github.com/bmboucher/wingspan/blob/main/docs/TRAINING.md)
- Clip ratio and epochs: MAPPO reports that too many epochs or minibatches and ε>0.2 hurt stability. — [arXiv:2103.01955](https://arxiv.org/html/2103.01955v4)
- Sample inefficiency: on-policy PG needs millions of games (Big 2 about 3M; OpenAI Five about 2M frames per batch over 10 months). — [arXiv:1808.10442](https://arxiv.org/pdf/1808.10442); [arXiv:1912.06680](https://arxiv.org/abs/1912.06680)
- Learned in this repo: per the user's memory, the repo-root TRAINING_LESSONS.md says never blend win and score in the value target, and to use margin for point games. That is consistent with the Big 2 and bmboucher margin rewards above (not an external source).

### Inferences
- Pure latest-self play worked in 4-player card games (Big 2), possibly because high chance variance already diversifies outcomes. Strategy-heavy games with rock-paper-scissors structure (Dota, Stratego) used pools or regularization. For Wingspan, a small past-checkpoint mix is cheap insurance, but the Big 2 evidence suggests it is not required.

### Gaps
- No source quantified strategy cycling or non-transitivity in a tabletop PPO run with an Elo or Nash-averaging analysis.
- Sensitivity to reward scale was not measured directly in any fetched source. The only evidence is practitioner normalization practice.
