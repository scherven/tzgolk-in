# Search-based self-play RL (AlphaZero / MuZero / ExIt) in stochastic, hidden-information, multi-step-turn games

Scope note: about 20 tool calls. OpenReview PDFs (Gumbel MuZero, Stochastic MuZero) were behind a bot check. Gumbel details come from an ICLR full-text mirror. Stochastic MuZero numbers come only from abstracts and secondary sources. The KataGo paper was read in full from the arXiv PDF.

## Q1. AlphaZero / MuZero / Gumbel / Stochastic MuZero / ExIt / Polygames: low simulation counts and flat visit-count targets

### Takeaway
Visit-count policy targets are unreliable when simulations are few relative to the branching factor. With 16 or fewer simulations, MuZero fails to learn 9x9 Go. Gumbel MuZero/AlphaZero instead uses Gumbel-Top-k sampling, Sequential Halving and a completed-Q-value policy target, which keeps learning reliable at 2 simulations. With many simulations, plain AlphaZero is fine and often slightly better. Stochastic MuZero adds afterstates and chance codes, and reportedly matches AlphaZero-with-true-model in backgammon and 2048.

### Cited Findings
- **Gumbel failure mode:** AlphaZero's visit-count target gives no guaranteed policy improvement when simulations are few relative to actions. The paper's counterexample has q=(0,0,1) and π=(0.5,0.3,0.2). The policy's value is 0.2, but choosing the best of the top-2 most probable actions yields 0. — [Danihelka et al. 2022 full text (ICLR mirror)](https://object.cloud.sdsc.edu/v1/AUTH_da4962d3368042ac8337e2dfdd3e7bf3/ml-papers-txt/ICLR/2022/policy_improvement_by_planning_with_gumbel__15d5fc26.txt)
- **Gumbel root mechanics:**
  - Sample m actions without replacement via Gumbel-Top-k on g+logits, with m=min(n,16) for Go and min(n,18) for Atari.
  - Sequential Halving spends n simulations among them and halves the candidates each phase.
  - The final action is argmax of g + logits + σ(q̂), where σ(q̂) = (c_visit + max_b N(b))·c_scale·q̂. Settings are c_visit=50, c_scale=1.0 for Go and chess, and 0.1 for Atari.
  - Using the same Gumbel values in both steps guarantees policy improvement when Q-values are correct.
  — [same](https://object.cloud.sdsc.edu/v1/AUTH_da4962d3368042ac8337e2dfdd3e7bf3/ml-papers-txt/ICLR/2022/policy_improvement_by_planning_with_gumbel__15d5fc26.txt)
- **Completed-Q policy target:** π' = softmax(logits + σ(completedQ)). Unvisited actions get the mixed value estimate v_mix, i.e. zero advantage. The loss is KL(π', π) over all actions. Without completed Q-values, the TRPO/MPO MuZero variants failed to produce policy improvement. — [same](https://object.cloud.sdsc.edu/v1/AUTH_da4962d3368042ac8337e2dfdd3e7bf3/ml-papers-txt/ICLR/2022/policy_improvement_by_planning_with_gumbel__15d5fc26.txt)
- **9x9 Go (trained with n = 2/4/16/32/200, evaluated at 800 sims):**
  - MuZero fails to learn with 16 or fewer simulations.
  - Gumbel MuZero "learns reliably even with 2 simulations".
  - Speedups in training steps versus MuZero at n=200: Gumbel n=32 is 5.9x, n=16 is 11.3x, n=8 is 16.2x, n=4 is 24.3x.
  - On 19x19 Go (n=400), Gumbel MuZero is not worse than MuZero.
  - The authors say the modifications are "most helpful when using a small number of simulations, relative to the number of actions", and that with many simulations AlphaZero works well.
  - Atari Ms Pac-Man: MuZero fails at 4 or fewer simulations; Gumbel works at n=2.
  — [same](https://object.cloud.sdsc.edu/v1/AUTH_da4962d3368042ac8337e2dfdd3e7bf3/ml-papers-txt/ICLR/2022/policy_improvement_by_planning_with_gumbel__15d5fc26.txt)
- **Independent replication, MiniZero (9x9 Go, 8x8 Othello, 4x GTX 1080Ti, 600k self-play games, 60k steps at batch 1024):**
  - In Go, AlphaZero/MuZero at 200 sims beat all Gumbel settings at 2 or 16 sims.
  - In Othello, Gumbel at 2 sims roughly matched 16 sims.
  - Per-iteration cost in Othello: α0 (n=200) took 378.5 s, Gumbel α0 (n=16) 40.6 s, Gumbel α0 (n=2) 23.3 s.
  - At equal wall-clock time, Gumbel α0 n=2 was about equal to α0 n=200.
  - A "progressive simulation" schedule (2 rising to 200 sims at the same total budget) trailed until about 90% of training, then finished stronger in both games.
  — [MiniZero (Wu et al. 2023)](https://ar5iv.labs.arxiv.org/html/2310.11305)
- **Stochastic MuZero:** learns a stochastic model with afterstates and chance codes and runs a stochastic tree search. It reports matching or exceeding state of the art on 2048 and backgammon. — [paperswithcode summary](https://astro.paperswithcode.com/paper/planning-in-stochastic-environments-with-a); [ICLR 2022 poster](https://iclr.cc/virtual/2022/poster/6832)
- **Stochastic MuZero in backgammon (secondary source):** it matches an AlphaZero baseline that plans with a true simulator and exceeds gnubg 3-ply with large searches. A later paper notes this was not evaluated against run-time cost. — [PureTD (arXiv 2608.15146), via search snippet](https://arxiv.org/pdf/2608.15146)
- A community pseudocode config uses num_simulations=1600 for backgammon. This is a configuration value, not a measured result. — [Mononofu gist](https://gist.github.com/Mononofu/7548d8aa4bf94e12bc7eb7662fd60b56)
- **LightZero benchmark:** Stochastic MuZero only marginally beats MuZero in stochastic environments, and runs into limitations as stochasticity grows. — [LightZero (arXiv 2310.08348), via snippet](https://arxiv.org/pdf/2310.08348)
- **Expert Iteration:** ExIt beats REINFORCE for training a Hex network. Its from-scratch tree-search agent defeats MoHex 1.0, the last publicly released Olympiad champion. The v2 revision added a value network and reported a reduced effect size in the TPT vs CAT target experiment. — [Anthony et al. 2017](https://arxiv.org/abs/1705.08439)

### Inferences
- **Flat or near-flat visit counts:** Wingspan-style decisions combine large action counts with long multi-step turns and modest budgets. At 16–200 sims spread over many actions, the visit distribution mostly echoes the prior plus noise, so the policy target teaches little. Gumbel root search with a completed-Q target is the best-documented fix. A cheaper alternative is KataGo's pruning (Q3).
- **Most relevant evidence:** MiniZero's equal-wall-clock result (2 Gumbel sims about equal to 200 AZ sims in Othello) is the most practically relevant data point for limited compute.

### Gaps
- Exact Stochastic MuZero numbers were not retrieved, because OpenReview blocked the fetch. This covers the 2048 score, backgammon win rate against GNUbg, simulation counts and compute.
- Polygames and Sampled MuZero were not researched within the budget.
- Exact ExIt simulation counts were not retrieved.

## Q2. Determinization / PIMC and ISMCTS for hidden information

### Takeaway
Determinization (sampling hidden state, then running perfect-information search) suffers from strategy fusion and non-locality. ISMCTS searches over information sets to reduce strategy fusion. In practice, determinized or sampled search is still the default in hobbyist and research AlphaZero ports of card and board games. Strong AlphaZero-style Catan and Splendor agents exist with hidden opponent hands and chance handled in MCTS.

### Cited Findings
- **Strategy fusion:** determinization assumes different moves can be chosen in states the player cannot tell apart. Long et al. measure this with synthetic game trees. — [Browne et al. MCTS survey](http://cs.gettysburg.edu/~tneller/cs371/mcts-survey.pdf)
- **ISMCTS:** Whitehouse/Cowling et al. search trees of information sets. Each iteration samples a determinization and restricts selection, expansion and simulation to the compatible parts of the tree. This reduces strategy fusion. — [MCTS review (Świechowski et al. 2021)](https://arxiv.org/pdf/2103.04931)
- In card games, determinization can be ineffective because of strategy fusion and non-locality. — [MCTS review](https://ar5iv.labs.arxiv.org/html/2103.04931)
- **Dou Di Zhu:** using expectimax instead of determinization to overcome strategy fusion helped more than having a perfect opponent model. — [Browne et al. survey](http://cs.gettysburg.edu/~tneller/cs371/mcts-survey.pdf)
- Hanabi: re-determinizing ISMCTS has been studied. — [Goodman, CoG 2019](https://arxiv.org/html/1902.06075v2)
- **Multi-action turns with hidden information:** there is a thesis applying MCTS to multi-action turn-based games with hidden information. — [AFIT thesis](https://scholar.afit.edu/cgi/viewcontent.cgi?article=5909&context=etd)
- **cestpasphoto/alpha-zero-general:** a CPU AlphaZero for Catan, Splendor, Azul, Santorini, Akropolis and others.
  - Splendor has "proper MCTS handling of 'chance'" for deck reveals.
  - In Catan, the AI "never sees the opponents' resource and development cards, nor the content of the development deck".
  - Catan caps bank/port trades at 6 per turn "to keep the search depth bounded".
  - Results: Catan about 90%+ against a greedy player; Akropolis 75%+ against "Undefeated Strategy"; Santorini 90%+ against Ai Ai and 95%+ against BoardSpace AI.
  - Simulation curriculum runs 100→200→400→800; 800 is recommended for Splendor. The author prefers a smaller network with more simulations on CPU.
  — [GitHub README](https://github.com/cestpasphoto/alpha-zero-general)
- **PokeZero (Pokémon TCG):** the search currently reads the opponent's hand from the engine (an oracle), so tree statistics are conditioned on hidden information. — [PokeZero](https://github.com/dhruvcharan13/PokeZero)
- **Trick-taking card game thesis:** applies AlphaZero with determinization; one variant estimates value with random rollouts instead of the value head. — [Univ. of Turku thesis](https://www.utupub.fi/server/api/core/bitstreams/51feb539-36ec-43ec-b688-ac4cc00501a4/content)
- **SkyNet (Skyjo, stochastic partially observable card game):** MuZero plus ego-conditioned auxiliary winner and rank heads, with no explicit belief search. It reaches a 75.3% peak win rate against baseline MuZero (+194 Elo, 1000-game matches) and 0.720 against heuristic opponents (baseline 0.466). It underperforms early until throughput is sufficient. — [arXiv 2603.27751](https://arxiv.org/abs/2603.27751)
- **MTG ManaMind project discussion:** proposes replacing determinized MCTS with a blueprint policy plus decision-time belief search. — [GitHub issue](https://github.com/anchapin/manamind/issues/16)
- **MAPLE:** aggregates policy evaluation over multiple sampled states for AlphaZero in imperfect-information games. Title and abstract only. — [arXiv 2605.24139](https://arxiv.org/pdf/2605.24139)

### Inferences
- **When hidden info matters less:** if it is mostly "unknown future draws plus opponent hand" and not bluffing-centric, as in Catan, Splendor and Wingspan, sampling-based determinization inside AlphaZero works acceptably in practice. The pathologies matter most where information-gathering or concealment is central.
- **Oracle leak:** an engine that gives search access to hidden cards (like PokeZero's) inflates tree statistics. This is worth checking in any determinizer.

### Gaps
- No primary sources were retrieved for:
  - Long & Sturtevant 2010 ("Understanding the success of PIMC") quantitative results.
  - Skat (Kermit) and Bridge (GIB) PIMC results.
  - Cowling's Lord of the Rings: The Confrontation results.
  - Hearthstone, Magic, Dominion, Carcassonne, 7 Wonders and Terraforming Mars agent numbers.
- No published Wingspan MCTS/RL agent was found.

## Q3. Value-target noise from chance; fixes

### Takeaway
A single noisy final outcome per game is the bottleneck for the value head. KataGo's explicit diagnosis motivates playout cap randomization and auxiliary score and ownership targets. These were the two biggest general wins in its ablations: 1.37x and 1.65x training-time factors. Mixed and bootstrapped value targets (soft-Z, A0C, greedy-backup A0GB) beat the pure-outcome AlphaZero target on Connect-Four and Breakthrough.

### Cited Findings
- KataGo: "the game outcome value target is highly data-limited, with only one noisy binary result per entire game". — [Wu 2019](https://arxiv.org/pdf/1902.10565)
- **KataGo's heuristic for auxiliary targets:** "whenever a desired target can be expressed as a sum, conjunction, or disjunction of separate subevents… predicting those subevents is likely to help", because it localizes credit assignment. — [Wu 2019](https://arxiv.org/pdf/1902.10565)
- **KataGo score belief losses:** a "pdf" loss (one-hot final score) plus a "cdf" loss with weight 0.02. Its utility includes a score term: c_score · f(x/b) with f ≈ arctan-shaped, and c_score = 0.5 in the illustrated curve. — [Wu 2019](https://arxiv.org/pdf/1902.10565)
- **Willemsen, Baier & Kaisers 2021:** a three-dimensional family of value targets covering AlphaZero's z, soft-Z, A0C and the new A0GB (greedy backup). In a tabular domain A0GB finds the optimal policy where the original target does not. On Connect-Four and Breakthrough, soft-Z, A0C and A0GB all beat the original target and train faster. — [CWI record](https://ir.cwi.nl/pub/30870); [Springer PDF](https://link.springer.com/content/pdf/10.1007/s00521-021-05928-5.pdf)
- Practitioner write-up on improving the value target, such as mixing z with search Q. Not fetched. — [Oracle "Lessons from AlphaZero part 4"](https://medium.com/oracledevs/lessons-from-alphazero-part-4-improving-the-training-target-6efba2e71628)
- SkyNet's auxiliary winner and rank heads gave +194 Elo in a stochastic card game. — [arXiv 2603.27751](https://arxiv.org/abs/2603.27751)

### Inferences
- **For point-based euro games:** per-player final-score (or margin) distribution heads are the direct analogue of KataGo's score and ownership targets. Per-category score decomposition (e.g. per scoring source) fits KataGo's "sum of subevents" heuristic.
- **Keep them as auxiliaries:** they should be auxiliary losses or a bounded score utility, not blended into the win target. This matches the repo's own TRAINING_LESSONS.

### Gaps
- No source was found that quantifies value-noise effects specifically under dice or card chance in AlphaZero.
- The averaging-over-chance-outcomes target is not covered.
- n-step/TD-λ targets in board-game AlphaZero (beyond Willemsen) are not covered.

## Q4. KataGo techniques and what generalizes

### Takeaway
KataGo was about 50x more compute-efficient than ELF. Its general techniques include playout cap randomization, forced playouts with policy target pruning, auxiliary opponent-policy targets, global pooling and score/ownership heads. Ablation factors in its paper multiply to about 9.1x, and the gains grew later in training.

### Cited Findings
- **Compute comparison:**
  - AlphaZero: about 41 TPU-years.
  - ELF: 2000 V100s for about 13–14 days, about 74 GPU-years.
  - KataGo surpassed ELF after about 27 V100s × 19 days, about 1.4 GPU-years (maximum 28 GPUs).
  — [Wu 2019](https://arxiv.org/pdf/1902.10565)
- **Playout cap randomization:** a full search (cap N) on a proportion p=0.25 of turns, which are the only turns recorded for policy training. Fast searches (cap n) are used otherwise, with no Dirichlet noise. (N,n) started at (600,100) and annealed to (1000,200). It beat fixed caps N ∈ {100,150,200,250,600}. — [Wu 2019](https://arxiv.org/pdf/1902.10565)
- **Forced playouts and policy target pruning:**
  - Each root child with any playouts gets n_forced = (k·P(c)·ΣN)^½, with k=2.
  - Afterwards, extra playouts are subtracted from non-best children while their PUCT stays below the best child's, and children reduced to 1 playout are pruned.
  - This decouples the policy target from exploration noise.
  — [Wu 2019](https://arxiv.org/pdf/1902.10565)
- **Auxiliary opponent-reply policy target:** weight 0.15, a "modest but clear benefit". — [Wu 2019](https://arxiv.org/pdf/1902.10565)
- **Ablation table** (Elo at about 2 days; training-time factor without each component; baseline 1329):

  | Component removed | Elo | Training-time factor |
  |---|---|---|
  | Playout cap randomization | 1242 | 1.37x |
  | Forced playouts + policy target pruning | 1276 | 1.25x |
  | Global pooling | 1153 | 1.60x |
  | Auxiliary policy targets | 1255 | 1.30x |
  | Auxiliary ownership + score targets | 1139 | 1.65x |
  | Game-specific features | 1168 | 1.55x |

  The product is about 9.1x. — [Wu 2019](https://arxiv.org/pdf/1902.10565)

### Inferences
- **Game-agnostic techniques:** playout cap randomization, policy target pruning and opponent-policy auxiliary targets carry over to any game. Score and ownership heads map to final-score and score-component heads in euro games.
- **Interaction with Gumbel:** policy target pruning addresses the same "noisy or flat visit target" issue Gumbel addresses, but at higher simulation counts.

### Gaps
- KataGo's later "dynamic score utility" docs, beyond the paper appendix, were not fetched.

## Q5. Sample efficiency, compute, and AlphaZero vs PPO

### Takeaway
Hard numbers exist mostly for perfect-information games: Go (KataGo 1.4 GPU-years) and 9x9 Go/Othello (MiniZero, 600k games on 4x 1080Ti). Hobbyist euro-game AlphaZero runs on CPU with 100–800 sims and reports strong results against bots, but gives no total compute. No head-to-head AlphaZero vs PPO study on a stochastic hidden-information board game was found. The closest is ExIt beating REINFORCE on Hex.

### Cited Findings
- KataGo compute: see Q4. — [Wu 2019](https://arxiv.org/pdf/1902.10565)
- MiniZero budget: 600k self-play games and 60k steps at batch 1024 for 9x9 Go and Othello on 4x GTX 1080Ti. α0 at n=200 took about 378 s per iteration × 300 iterations, roughly 31 h (derived). — [MiniZero](https://ar5iv.labs.arxiv.org/html/2310.11305)
- ExIt outperforms REINFORCE on Hex. — [Anthony et al. 2017](https://arxiv.org/abs/1705.08439)
- cestpasphoto claims a "25-100x speed improvement" from CPU optimization. Total training time is not given. — [GitHub](https://github.com/cestpasphoto/alpha-zero-general)

### Inferences
- **Reasonable compute targets for a Wingspan-scale project:** hundreds of thousands of self-play games and tens of thousands of SGD steps, by analogy to MiniZero's 600k games for small board games. Expect more games for chance-heavy outcomes.

### Gaps
- No AlphaZero vs PPO head-to-head was found for Connect4/Hex/OpenSpiel card games within the budget.
- No published agents with compute numbers were found for Catan, Terraforming Mars, 7 Wonders, Dominion or Wingspan.
