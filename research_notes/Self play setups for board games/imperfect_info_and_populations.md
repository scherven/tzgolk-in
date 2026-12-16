# Imperfect-Information Game-Theoretic Methods and Population/League Training: When a Game Actually Needs Them

## Q1. CFR-family and search-with-beliefs methods: what they are, what game properties require them, what scale they handle

### Takeaway
CFR-family methods (Deep CFR, DREAM, ESCHER), belief-state search (DeepStack/Libratus/ReBeL/Student of Games), and equilibrium-seeking RL (NFSP, R-NaD, MMD) exist because, in **two-player zero-sum games where hiding and inferring private information is strategically central (bluffing, deployment, signalling)**, deterministic best-response play is exploitable and plain self-play can cycle. Their guarantees hold only in 2p zero-sum. Belief-search methods scale with the number of information states per public state, so they break down when there is a lot of private information and little common knowledge. The authors themselves name Recon Chess and games with "much more hidden information than poker" as failure cases.

### Cited Findings

**Theory and guarantee scope**
- CFR guarantees convergence to Nash only in two-player zero-sum games. In all finite games it guarantees only that counterfactual regrets grow sublinearly, so average performance matches the best fixed strategy in hindsight. — [Brown & Sandholm, Pluribus, Science 2019 (PDF)](https://par.nsf.gov/servlets/purl/10119653)
- No polynomial-time algorithm is known for Nash in 2p non-zero-sum games. Zero-sum games with 3+ players are at least as hard, and even approximating Nash is hard. Equilibrium selection also fails: if each player independently picks a Nash equilibrium, the joint profile may not be one. — [Pluribus paper](https://par.nsf.gov/servlets/purl/10119653)

**Deep CFR variants**
- **NFSP** (Heinrich & Silver 2016) was the first deep RL method to approach Nash from self-play. In Leduc poker it approached Nash where common RL methods diverged, and in Limit Texas Hold'em it approached the performance of a strong competitor. — [arXiv 1603.01121](https://www.arxiv.org/abs/1603.01121)
- **Deep CFR** (Brown, Lerer, Gross, Sandholm, ICML 2019) is the "first non-tabular variant of CFR to be successful in large games". It proves ε-Nash convergence in 2p zero-sum and outperforms NFSP in poker variants including heads-up limit Hold'em. — [arXiv 1811.00164](https://arxiv.org/pdf/1811.00164v3.pdf)
- **DREAM** (Steinberger, Lerer, Brown 2020) is model-free: it samples one action per decision point and uses learned advantage baselines. It reports state of the art among model-free methods on Leduc and Flop Hold'em. It fixes earlier neural CFR's need for an exact simulator. — [arXiv 2006.10410](https://arxiv.org/pdf/2006.10410.pdf)
- **ESCHER** (McAleer, Farina, Lanctot, Sandholm, ICLR 2023):
  - It drops importance sampling and uses a learned history value function directly.
  - Its regret-estimate variance is "orders of magnitude lower" than DREAM's.
  - In dark chess it beats DREAM and NFSP head-to-head more than 90% of the time.
  - Ablations show both changes are needed.
  - These are the authors' own results; I found no independent replication.
  - [arXiv 2206.04122](https://arxiv.org/abs/2206.04122)
- **MMD** (magnetic mirror descent; Sokota, …, Kolter, Brown, ICLR 2023):
  - It is mirror descent plus proximal regularization toward a "magnet" policy.
  - It is the first first-order solver with linear convergence to quantal response equilibria in extensive-form games.
  - As a tabular solver it is competitive with CFR, and as deep RL it is competitive with PPO on Atari/MuJoCo.
  - It beats NFSP on 3x3 Abrupt Dark Hex.
  - The practical point: one RL algorithm doubles as a game solver.
  - [arXiv 2206.05825](https://arxiv.org/abs/2206.05825); [code](https://github.com/ssokota/mmd)

**Search-with-beliefs (poker lineage)**
- **Libratus** (CMU, Jan 2017) beat four top heads-up no-limit (HUNL) specialists over 120,000 hands in 20 days by 147 mbb/hand. — [CMU news](https://www.cmu.edu/news/stories/archives/2017/december/ai-inner-workings.html); [IJCAI 2017](https://ijcai.org/proceedings/2017/772.md)
- **DeepStack** (Science 2017) beat 10 of 11 professionals with statistical significance, at roughly 3,000 hands each. — [Nature news](https://www.nature.com/news/how-rival-bots-battled-their-way-to-poker-supremacy-1.21580)
- Heads-up *limit* hold'em (about 10^13 decision points) was essentially solved in 2015. — [Nature news](https://www.nature.com/news/how-rival-bots-battled-their-way-to-poker-supremacy-1.21580)
- **ReBeL** (Brown, Bakhtin, Lerer, Gong, NeurIPS 2020):
  - It redefines "state" as a public belief state (PBS): a distribution over states set by public observations plus all agents' policies, which are assumed to be common knowledge.
  - It provably converges to Nash in any 2p zero-sum game and reduces to something AlphaZero-like in perfect-information games.
  - HUNL results:
    - Beat Slumbot by 45 ± 5 mbb/g and BabyTartanian8 by 9 ± 4.
    - Scored 881 ± 94 against LBR.
    - Beat top pro Dong Kim by 165 ± 69 over 7,500 hands. For comparison, Libratus beat Kim by 29 ± 78.
  - Compute: training used a single machine; data generation used 90 DGX-1 machines (8× V100 each) for HUNL, with up to 128 machines with 8 GPUs each mentioned. Liar's Dice needed 1 GPU and 60 CPU threads.
  - Stated limitation: the network input "grows linearly with the number of infostates in a public state". This is "intractable in games such as Recon Chess that have strategic depth but very little common knowledge", and the guarantees hold only for 2p zero-sum.
  - [ReBeL arXiv 2007.13544](https://arxiv.org/pdf/2007.13544)
- **Pluribus** (6-player NLHE, Science 2019):
  - Blueprint: 8 days on a 64-core server, 12,400 CPU core hours, under 512 GB RAM, about $144 at spot prices.
  - Live play: two Intel Haswell E5-2695 v3 CPUs and under 128 GB. For comparison, AlphaGo used 1,920 CPUs and 280 GPUs.
  - Results: 5 humans + 1 AI, won 48 mbb/game (SE 25), p = 0.028. 1 human + 5 AI copies, won 32 mbb/game (SE 15) over 10,000 hands, p = 0.014.
  - [Pluribus paper](https://par.nsf.gov/servlets/purl/10119653)
- **Student of Games** (Schmid et al., Science Advances 2023):
  - Combines growing-tree CFR (GT-CFR) search, PBS values and self-play to play chess, Go, poker and Scotland Yard.
  - Chess: weaker than AlphaZero (+420 vs +592 relative Elo).
  - Go: much weaker than AlphaZero (+1,970 vs +3,139; won 2 of 400 games against AlphaZero at 8,000 simulations).
  - Poker: beat Slumbot by 7 ± 3 mbb/hand.
  - Scotland Yard: beat PimBot with a 55% win rate.
  - Compute is on the order of AlphaZero's: 3,500 concurrent actors on TPUv4, 1M–17M training steps.
  - Stated limitation: it must enumerate the information states in each public state, which "can be prohibitively expensive".
  - [PMC full text](https://pmc.ncbi.nlm.nih.gov/articles/PMC10651118); [arXiv 2112.03178](https://arxiv.org/pdf/2112.03178)
- Co-author Finbarr Timbers reportedly said SoG would "fall flat" in games with much more hidden information than poker. This is a press quote. — [LiveScience](https://www.livescience.com/technology/artificial-intelligence/student-of-games-is-the-1st-ai-master-different-games-like-chess-and-poker)

**Model-free equilibrium RL at huge scale: DeepNash / R-NaD (Stratego, Science 2022)**
- Stratego's game tree has about 10^535 nodes, versus about 10^164 for poker. Each player has about 10^66 possible deployments, versus about 10^3 hole-card pairs in poker. — [arXiv 2206.15378](https://ar5iv.labs.arxiv.org/html/2206.15378)
- Search-based imperfect-information methods were judged intractable for Stratego because the search space becomes intractable. — [arXiv 2206.15378](https://ar5iv.labs.arxiv.org/html/2206.15378)
- R-NaD iterates three steps: reward transformation toward a regularization policy, replicator dynamics to a fixed point, and replacing the regularization policy with that fixed point. It converges rather than "cycling around" Nash. DeepNash uses no search. — [arXiv 2206.15378](https://ar5iv.labs.arxiv.org/html/2206.15378); [DeepMind blog](https://deepmind.google/discover/blog/mastering-stratego-the-classic-game-of-imperfect-information/)
- Compute: 768 TPU nodes for learners and 256 for actors, up to 7.21M learner steps, batches of 768 trajectories. — [arXiv 2206.15378](https://ar5iv.labs.arxiv.org/html/2206.15378)
- Results: at least 97.1% wins against each of eight Stratego bots it never trained against. On Gravon it won 42 of 50 games (84%) and ranked top-3 all-time. — [arXiv 2206.15378](https://ar5iv.labs.arxiv.org/html/2206.15378)
- The authors argue deterministic decisions are "theoretically unsound" in imperfect-information games, and bluffing about piece identity is central to Stratego. — [arXiv 2206.15378](https://ar5iv.labs.arxiv.org/html/2206.15378)

### Inferences
- Properties that make these methods *necessary*:
  - Two-player (or effectively two-team) zero-sum payoffs.
  - Private information whose value depends on the opponent *not knowing it*: bluffing, deception, deployment.
  - Opponents who can profit by reading your actions as signals about your hidden state.
  - In poker and Stratego, a deterministic or "honest" policy is directly exploitable.
- Properties that make them *overkill*:
  - Hidden information is mostly about what you *will* draw (chance), not what you *hold*.
  - Your actions reveal little that opponents can exploit.
  - Interaction is indirect (racing or competing for shared resources).
  - More than 2 players or score-based payoffs, where the guarantees vanish anyway.
- Cost ladder, all from the cited figures:
  - NFSP, MMD, R-NaD: ordinary RL cost and no search, but at DeepNash scale about 1,000 TPU nodes.
  - Deep CFR, DREAM, ESCHER: need many traversals and sampling-variance control. They have been shown on poker variants and dark chess, not on large board games.
  - ReBeL, SoG: belief search requiring enumeration of infostates per public state. This is infeasible when private hands are large combinatorial sets, such as drafting a hand of 5–8 cards from 170+ unique cards.
- For a Wingspan-like game, PBS-based methods would need a belief over each opponent's hand drawn from about 170 birds. That is many orders of magnitude larger than poker's 1,326 hole-card combinations, which is exactly the regime the ReBeL and SoG authors flag as intractable.

### Gaps
- No exact compute figures for DeepStack or Libratus blueprints were retrieved.
- The DeepStack total hand count could not be confirmed: about 3,000 hands per pro is from Nature news, and the "44,000" figure was not confirmed.
- No head-to-head study was found comparing Deep CFR, DREAM, or ESCHER against PIMC/AlphaZero-style agents on a euro-style board game.

---

## Q2. How much does hidden information matter in "solitaire-like" euro games? Evidence that determinized or perfect-info agents are near-optimal

### Takeaway
Theory (Long et al. 2010) shows perfect-information Monte Carlo (PIMC, i.e. determinization) does well when three game properties hold. **Leaf correlation is high** (outcomes don't hinge on a single hidden card), **disambiguation is fast** (hidden information gets revealed quickly as play proceeds), and **bias is near neutral**. Hidden-hand, point-scoring euro games mostly satisfy these. Empirically, strong agents for hidden-hand tabletop games have been built with AlphaZero/TD-style self-play or determinized MCTS, without game-theoretic machinery:
- 7 Wonders Duel: AlphaZero-style ZeusAI won 68% against top humans.
- Race for the Galaxy: Keldon's TD-learning neural net.
- Dominion: RL agents.
- Splendor, Jaipur, Lost Cities: ensemble-determinization MCTS.

No published study directly measures how far a determinized agent is from equilibrium in Wingspan, Terraforming Mars, or Splendor. The "near-optimal" claim is inferred, not measured.

### Cited Findings
- **PIMC theory:** Long, Sturtevant, Buro & Furtak (AAAI 2010) explain PIMC's success (expert-level Bridge and Skat) with three properties: leaf correlation, bias, and disambiguation. Games that become perfect-information quickly (high disambiguation) favour PIMC. — [AAAI article](https://ojs.aaai.org/index.php/AAAI/article/view/7562); [Sturtevant page](https://www.cs.du.edu/~sturtevant/papers/long2010understanding.html)
- **PIMC failure modes:**
  - Strategy fusion: choosing different actions in sampled worlds that the player can't actually tell apart.
  - Non-locality: ignoring what the opponent knows.
  - Remedies are ISMCTS (Cowling, Powley, Whitehouse) and Extended PIMC, which postpones the perfect-information evaluation. With enough depth, Extended PIMC provably removes strategy fusion in finite games.
  - [Extended PIMC arXiv 2408.02380](https://arxiv.org/pdf/2408.02380); [Cowling et al. 2012 ISMCTS](https://eprints.whiterose.ac.uk/75048/1/CowlingPowleyWhitehouse2012.pdf)
- **Collectible card game application:** A later CCG study found strong disambiguation (playing cards from hand shrinks the belief set dramatically), near-neutral bias, and high leaf correlation, so it is a PIMC-friendly game. — [arXiv 2212.05208](https://arxiv.org/pdf/2212.05208v1.pdf) (from search-snippet context; full text not read)
- **Magic: The Gathering:** ensemble determinization MCTS was studied with hidden and random information assumed known to all players. — [Cowling, Ward, Powley 2012](https://eprints.whiterose.ac.uk/75050/1/EnsDetMagic.pdf)
- **Splendor, Jaipur, Lost Cities:** these are 2026 benchmarks for ensemble-determinization MCTS with a dynamic number of determinizations. — [arXiv 2607.13007](https://arxiv.org/abs/2607.13007)
- **7 Wonders Duel (ZeusAI, 2024):**
  - It is AlphaZero-style: MCTS plus a roughly 92M-parameter Transformer, about 420k self-play games, up to 1k simulations per move.
  - It treats face-down reveals as chance ("afterstates", capped at 11 children) rather than hidden information. The paper calls 7WD "a game with no hidden information".
  - It won 26 of 38 games (68.4%) against top Board Game Arena (BGA) players.
  - [arXiv 2406.00741](https://arxiv.org/html/2406.00741v1)
- **Race for the Galaxy:** Keldon Jones's AI uses TD learning in the TD-Gammon tradition, knowledge-free self-play. One blog's reading of the code reports about 30,000 training games and 12 networks (one per expansion × player count). It shipped in the commercial digital game. No rigorous strength measurement was found. — [Benny Cheung blog](https://bennycheung.github.io/game-architecture-card-ai-3); [GDC 2018 note](https://gdconf.com/news/attend-gdc-2018-see-neural-networks-can-help-build-better-games)
- **Dominion:**
  - An RL baseline beats heuristic bots and is competitive with Provincial. The authors released over 2M Dominion Online games, restricted to 2p base set. — [arXiv 2405.06846](https://arxiv.org/html/2405.06846v1)
  - A geometric deep RL agent makes all decisions without heuristics and loses only to search-based methods in some configurations. — [AIIDE 2023](https://ojs.aaai.org/index.php/AIIDE/article/view/27518)
- **Terraforming Mars:** implemented in the Tabletop Games Framework (TAG) for strategy analysis. It is not a hidden-information study. — [AIIDE paper](https://ojs.aaai.org/index.php/AIIDE/article/download/18902/18667/22668)
- **Scotland Yard counterpoint:** the PIMC-style PimBot was state of the art and SoG beat it only 55–45, despite heavy game-theoretic machinery. Even in a pure hide-and-seek game, a perfect-info-sampling bot stayed competitive. — [SoG PMC](https://pmc.ncbi.nlm.nih.gov/articles/PMC10651118)

### Inferences
- In Wingspan, Terraforming Mars, Splendor, Race for the Galaxy, and 7 Wonders, private hands affect *your own* options far more than what opponents can exploit about you. Opponents interact mainly through:
  - shared markets (bird tray, card row, gem supply);
  - races (end-of-round goals, milestones);
  - occasional "take that" moves.
- In these games, hand contents leak only weakly through actions, and there is little incentive to mislead. This is the high-leaf-correlation, fast-disambiguation regime where PIMC works.
- The main errors a determinized or "perfect-info value net" agent makes:
  - **Strategy fusion:** over-valuing plans that depend on knowing the deck order. Fix: sample many determinizations, or use an information-set value net that never sees hidden information, trained from the acting player's observation only.
  - **Leaking own information:** this is minor in these games.
- A practical recipe consistent with the evidence:
  - The network observes only the acting player's information set, not opponents' hands or deck order.
  - The search samples determinizations, or runs ISMCTS-like search, over opponents' hands and the deck.
  - Training is standard AlphaZero-style self-play.
- Full CFR or PBS machinery is overkill unless the game has bluffing-style interaction. Examples that *do* matter: simultaneous blind bids, hidden-role elements, or a hand-reading-heavy endgame.

### Gaps
- There is no published quantitative measurement (e.g., exploitability, or a head-to-head against an equilibrium agent) of how far determinized agents are from optimal in Wingspan, Terraforming Mars, Splendor, Race for the Galaxy, or 7 Wonders (base, 3+ players).
- Keldon RftG strength figures and the SCOUT thesis results were not retrieved.
- No Wingspan-specific AI literature was found.

---

## Q3. Population / league training: AlphaStar, PSRO, fictitious self-play, opponent pools. When does latest-vs-latest self-play cycle or collapse, and how do you measure non-transitivity?

### Takeaway
Plain latest-vs-latest self-play is guaranteed to keep improving only in effectively monotonic (transitive) games. Real games look like "spinning tops": non-transitivity is largest at *intermediate* skill and shrinks near the top. A modest opponent pool of past checkpoints (OpenAI Five: 80% latest, 20% past) usually suffices to get through the cyclic middle. Full leagues with exploiters (AlphaStar) or PSRO are for strongly cyclic, strategy-rich 2p zero-sum games. Elo is misleading under cycles; use win-rate matrices, Nash averaging, or Nash clustering.

### Cited Findings
- **Spinning tops (Czarnecki et al., NeurIPS 2020):**
  - Strategies have transitive strength on the vertical axis and non-transitive cycles on the radial axis.
  - Non-transitivity is measured by:
    - Nash clustering: repeatedly peel off the support of the max-entropy Nash; cluster size measures non-transitivity at that strength level.
    - Relative population performance (RPP).
    - Counting length-3 cycles via diag(A³).
  - Games studied: Hex, Go 3x3/4x4, Quoridor, Tic-Tac-Toe and Misère, Connect Four, and StarCraft II (AlphaStar league payoffs).
  - Non-transitivity peaks mid-skill and falls off toward the top.
  - With small populations, training cycles in every game. Above a critical population size, training converges to the strongest policies in almost all experiments. Formally, fixed-memory fictitious play converges if the population is at least the size of the lowest Nash layer it occupies.
  - Naive self-play suffices only for monotonic games.
  - The paper was a borderline NeurIPS accept, and one reviewer questioned its significance.
  - [ar5iv 2004.09468](https://ar5iv.arxiv.org/html/2004.09468); [NeurIPS meta-review](https://papers.nips.cc/paper/2020/file/ca172e964907a97d5ebd876bfdd4adbd-MetaReview.html)
- **Re-evaluating Evaluation (Balduzzi et al., NeurIPS 2018):**
  - Elo assumes transitivity and "has no predictive power" in cyclic games.
  - An agent's Elo can be inflated by adding copies of agents it beats.
  - Proposed fixes: multidimensional Elo (mElo) and Nash averaging, which uses a max-entropy Nash of the meta-game and is invariant to redundant agents.
  - [arXiv 1806.02643](https://arxiv.org/abs/1806.02643)
- **OpenAI Five (Dota 2):** 80% of games against the latest parameters and 20% against past versions, to avoid "strategy collapse". Past opponents carry a quality score and are sampled by softmax. The score is lowered when the current agent beats that opponent, so harder opponents are sampled more. — [arXiv 1912.06680](https://arxiv.org/pdf/1912.06680)
- **TiZero (football)** also uses an 80/20 split, later shifting to win-probability-weighted sampling toward opponents it struggles against. — [arXiv 2302.07515](https://arxiv.org/pdf/2302.07515)
- **AlphaStar league (Nature 2019):**
  - Main agents train with prioritized fictitious self-play (PFSP), which samples opponents in proportion to how badly they beat the learner.
  - Main exploiters play only the current main agents to expose their weaknesses.
  - League exploiters use PFSP against the whole league to find systemic weaknesses and are not targeted by main exploiters.
  - Reported configuration: 3 main agents, 3 main exploiters, 6 league exploiters (secondary summary).
  - DeepMind motivates the league with rock-paper-scissors-style cycling under plain self-play.
  - [DeepMind blog](https://deepmind.google/discover/blog/alphastar-grandmaster-level-in-starcraft-ii-using-multi-agent-reinforcement-learning/); [UPenn summary](https://www.seas.upenn.edu/~cis520/papers/RL_for_starcraft.pdf); [TStarBot-X league study](https://arxiv.org/pdf/2011.13729)
- **PSRO (Lanctot et al., NeurIPS 2017):**
  - Generalizes double oracle to policies. It keeps an empirical meta-game of policies, solves it for a meta-strategy, and adds a best response each epoch.
  - Independent RL, fictitious play, iterated best response and double oracle are all special cases.
  - Any approximate best-response oracle works, including search or evolution.
  - [arXiv 1711.00832](https://arxiv.org/pdf/1711.00832); [PSRO survey, IJCAI 2024](https://arxiv.org/html/2403.02227v1)
- **R-NaD** is an alternative to populations for 2p zero-sum: it changes the learning dynamics themselves so that they converge instead of cycling. — [DeepNash arXiv](https://ar5iv.labs.arxiv.org/html/2206.15378)

### Inferences
- **Diagnostic for whether a game needs a league:**
  1. Keep checkpoints and compute a full cross-play win-rate matrix.
  2. Look for rock-paper-scissors triples (A beats B, B beats C, C beats A) at the current frontier. Count them via diag(A³), or check whether the max-entropy Nash has support larger than 1 among recent checkpoints.
  3. If newer checkpoints beat all older ones roughly monotonically, latest-vs-latest plus a small past pool is enough.
- **Euro games:** point-scoring euro games with large random setups (card draws, goals, bonus cards) probably sit near the transitive end. The engine-building skill axis is dominant, and randomness blurs counter-strategies. However, distinct archetypes (e.g., egg-engine vs predator vs tuck strategies in Wingspan) could form mid-skill cycles. That is exactly where the spinning-top paper predicts non-transitivity peaks.
- **Cheap insurance:** an OpenAI Five-style 80/20 latest/past pool with quality-score sampling costs little and guards against forgetting. A full AlphaStar-style league (exploiters) is justified only if cross-play shows persistent cycles.
- **Multiplayer:** in 3–5 player self-play, "past checkpoints in some seats" is the natural form of a pool.

### Gaps
- AlphaStar league compute numbers (TPUs, days, league size over time) were not retrieved from the primary Nature paper.
- No published non-transitivity measurement exists for any euro board game.
- No data was found on the critical population size for specific real games; the spinning-top paper gives no universal number.

---

## Q4. Multiplayer (3–5 player) self-play: no Nash guarantees, kingmaking, max^n vs paranoid, and how Pluribus and multiplayer board-game agents handled it

### Takeaway
With 3+ players, Nash equilibria are hard to compute, are not unique, and are not safe to play: one player's equilibrium is not guaranteed to work against others' choices. Practical systems therefore drop the equilibrium goal and just optimize empirical performance:
- Pluribus used CFR self-play with no convergence guarantee, plus search that lets opponents choose among a few continuation strategies.
- Multiplayer AlphaZero uses a vector value head (max^n-style).

Classic search offers two opponent models: max^n (each player maximizes its own score) and paranoid (all opponents gang up on you). Paranoid tends to be over-defensive, and Best-Reply Search is a compromise between the two. I found no source that formally treats kingmaking in learned agents.

### Cited Findings
- **Pluribus on multiplayer:**
  - Its algorithms "are not guaranteed to converge to a Nash equilibrium outside of two-player zero-sum games". Nevertheless "we observe that Pluribus plays a strong strategy".
  - The goal was empirically beating humans rather than a specific solution concept.
  - Depth-limited search assumes each opponent may switch among k = 4 continuation strategies at the leaves: the blueprint, plus variants biased toward folding, calling, and raising.
  - Copies of Pluribus don't adapt or know opponent identities, so they "could not intentionally collude".
  - [Pluribus paper](https://par.nsf.gov/servlets/purl/10119653); [Scientific American](https://www.scientificamerican.com/article/ai-conquers-six-player-poker/)
- **Pluribus cost:** about 12,400 core hours (about $144) for the blueprint and 2 CPUs for live play. Multiplayer imperfect-information play reached superhuman level on commodity compute when abstraction plus search was used. — [Pluribus paper](https://par.nsf.gov/servlets/purl/10119653)
- **Max^n vs paranoid:**
  - Max^n leaves hold n-tuples of scores, one per player.
  - Paranoid reduces the game to 2-player by assuming all opponents form a coalition against the root player.
  - Sturtevant (2002) found paranoid "widely outperforms" max^n in Chinese checkers, partly because of better pruning and branching factor.
  - Paranoid play is too defensive in some games (e.g., Sergeant Major).
  - Best-Reply Search was proposed to address the problems of both.
  - [Sturtevant 2002](https://cs.du.edu/~sturtevant/papers/sturtevant2002comparison.html); [Nijssen/Winands overview](https://dke.maastrichtuniversity.nl/m.winands/documents/Multi_Overview.pdf); [Best-Reply Search](https://dke.maastrichtuniversity.nl/m.winands/documents/BestReplySearch.pdf)
- **Multiplayer AlphaZero (Petosa & Balch 2019):**
  - It replaces the scalar negamax value with a value *vector*, one expected utility per player, and trains on (state, policy, outcome-vector) tuples. For example, a 3-player win is encoded as [1, −1, −1].
  - MCTS backs up each player's own component, which is max^n-style.
  - On simple 3-player games it consistently beat plain MCTS.
  - [arXiv 1910.13012](https://arxiv.org/pdf/1910.13012)
- **Opponent-pool practice:** OpenAI Five's past-opponent pool and AlphaStar's PFSP, cited in Q3, were both designed for 2-sided games. I found no multiplayer-specific league methodology with published results for board games.

### Inferences
- For 3–5 player point-scoring euro games:
  - Use a per-player value vector (max^n backup), as in Multiplayer AlphaZero. This is the standard and cheapest choice.
  - Paranoid assumptions would make an agent overly defensive in low-interaction engine builders, where opponents rarely target one player.
- **Payoff choice matters for kingmaking-like behaviour:**
  - A vector of each player's *own* outcome (win/rank or own margin) makes agents ignore who else wins. This is max^n's implicit assumption.
  - Zero-sum vectors (one wins, the rest lose, as in [1, −1, −1]) make all losers indifferent among themselves. That is where arbitrary "kingmaking" choices can arise late in the game.
  - Rank-based or margin-based utilities give losers a reason to keep maximizing their own placement.
- **Population diversity in seats:** filling some seats with past checkpoints or differently-styled agents is the multiplayer analogue of an 80/20 pool. It stops all seats co-adapting into a single convention. Pluribus's k = 4 biased continuation strategies are a lightweight version of this robustness idea at search time.
- **No guarantees exist for 3+ players.** Evaluation should therefore be empirical: round-robins with mixed seatings, measuring win rate and mean rank against fixed reference pools, not just self-play Elo.

### Gaps
- I found no peer-reviewed treatment of kingmaking in learned multiplayer board-game agents; the search turned up nothing using the term.
- No multiplayer (3+ player) league or PSRO results for board games were found. PSRO extensions to n-player exist in the survey literature, but specifics were not retrieved.
- No study was found comparing max^n vs paranoid backups in an AlphaZero-style learned agent for a stochastic euro game.
