# Proposal B: self-play training for Brass: Birmingham

Planner B, 2026-12-08. Inputs: the three lessons reports, `brass/` (README, RULES, state.rs, engine.rs, data.rs, determinize.rs), `wingspan/train/ppo.py`, `wingspan/RUNS.md`.

## 0. Thesis in five lines

1. **Start with PPO, but don't assume Brass is Wingspan.** Brass has a fully public board and a deterministic economy. The discards are public, so the only hidden information is the opponent's hand plus the deck, drawn from a pool whose make-up is known. I expect Brass to sit nearer Tzolk'in than Wingspan on the "does search pay" axis. So the plan **pre-registers the switch test** and runs a cheap proxy for it in stage 1, rather than discovering it after 4 days.
2. **The critic learns a residual on top of an exact, free baseline**: "VP margin if the era ended right now", computed by running `score_era` on a copy of the state. This is potential-based shaping written as a critic parameterisation. The policy objective is unchanged, and the critic stops spending capacity relearning the scoring rules. Every Brass project found the critic hard to learn, and this attacks that problem directly.
3. **Store games, not tensors.** A game is about 140 canonical action ids plus about 60 chance outcomes, roughly 250 B compressed. Keep every game ever played (about 1–2 GB for the whole 2p campaign). Rebuild training tensors by replaying through the engine. Encoder changes then become offline A/Bs on old data instead of new runs.
4. **The yardstick is margin against a frozen panel plus a learned best response** (exploitability). There is no external 2p Brass bot to lean on, so the gap to a best response is the measure that cannot saturate.
5. **Answer "which industries it likes" with interventions, not correlations.** Each test is paired and seat-rotated: ban an industry, force an opening, or swap a merchant layout. Everything those tests need is already in the stored game logs.

---

## 1. Algorithm

### Choice
- **Main line: PPO self-play, policy only**, ported from `wingspan/train/ppo.py` + `ppo_collect.rs`. Keep the proven knobs: 1,000 games per iteration, clip 0.2, 3 epochs, entropy 0.01, GAE λ 0.95, γ = 1, normalised advantages, 20% of games with a past net in one seat, and an LR anneal once the curve flattens.
- **Three structural changes from Wingspan, made at the start because they are hard to add later:**
  - the Φ-residual critic (§2);
  - the privileged critic input (§2);
  - store-games-not-tensors (§8).
- Each change sits behind a flag. Stage 1 runs a short paired A/B of "Wingspan port verbatim" vs "port + Φ-residual" so the gain can be attributed (§9).
- **Search is built in stage 1 as an evaluation tool, not as a trainer.** It is Gumbel IS-MCTS, searching only at `Act` decision points, and it uses `determinize` plus the net's prior and value. Sub-decisions (coal source, beer source, second link, sell more, discard) are played by the policy inside a simulation, not branched. That keeps the tree at about 76 turn-level nodes per game instead of 140, and avoids the Tzolk'in trap where `SIMS` applied per sub-decision. Uses:
  - play-time strength (the deliverable can use search even if training doesn't);
  - the "search-amplified self" reference in evaluation;
  - the switch test.

### Why PPO first, rather than search-first
- **A useful prior is needed before low-budget search is worth anything.** Both search-based Brass projects saw degenerate play from weak priors. Our only alternative is a hand-written prior, and Tzolk'in showed what those cost: a 4,836-line `FINDINGS-eval.md`.
- **PPO is the cheapest way to a good prior.** Wingspan reached −19 → −2 vs a strong external net in about 3M games, about a day of machine time.
- **Weak evidence against making search the trainer:** riverside234's Gumbel teacher contributed about 2% of policy movement. That was a design flaw, labels at about 2% of the loss, not proof that search fails. Still, it's no reason to make search the trainer by default.

### Evidence that would make me switch, and when it is checked

| When | Measurement | Switch rule (pre-registered) |
|---|---|---|
| **Stage 1** (pilot policy, ~2 h of training) | **Q-separability proxy.** At 500 sampled `Act` states, estimate the top-3 actions' values with 64 determinized policy rollouts each. Report the ratio (top-1 − top-2 gap) / SE. Wingspan c4a measured 0.8–1.4. | If the median ratio is **≥ 3**, search targets in Brass carry real signal. Pull decision D3 forward to the first PPO plateau and prepare the hybrid code during stage 2. If it is **≤ 1.5**, expect PPO to suffice and leave search for play time only. |
| **D3**: stage 2 plateau (3 flat evals, or 48 h) | **Search slope on the PPO net.** Raw policy vs Gumbel at 32 / 128 / 512 sims per turn, 400 paired seat-swapped deals each, margin with a 95% CI. | **≥ +4 VP mean margin at 128 sims, CI excluding 0** → stage 4a: expert-iteration hybrid. Search games are 15–25% of each iteration. Their completed-Q targets make up **≥ 30% of the policy loss** (riverside's lesson), and PPO continues on the rest. **< +1.5 VP** → stay with PPO and use search only at play time. **Between the two** → user decision, with the numbers shown. |
| **D3** | **Learned best-response exploitability** (§5). | If a best response trained for 2 h against the frozen champion gains **> +8 VP margin**, the weakness is exploitability, not search depth. Add league exploiters / PFSP opponents before anything else. |

The rule also runs in the other direction: if the hybrid's paired margin over pure PPO at equal wall-clock is not ≥ +2 VP after 24 h, revert.

---

## 2. Value / reward target, heads, critic

### Reward (the policy objective): one quantity, linear
- **2p:** final margin `(VP_me − VP_opp) / S`, given at the seat's last decision. S is set from the pilot's margin SD (about 2 SD, likely 40–60 VP). **No win blend.** Winner tie-breaks (income, then money) add ±0.5 VP at most.
- **3–4p:** `VP_me − mean(VP_others)`. It is identical to the 2p rule at n = 2, so the code never branches on player count. It is zero-sum, smooth and lower variance than `− max(others)`.
  - One A/B is planned at the 4p stage: `− max(others)`, and a rank-points variant (+1, +⅓, −⅓, −1).
  - Different player counts get separate nets (§3), so S is per player count.

### Critic = Φ + learned residual
- `Φ(s)` = per-seat banked VP + what `score_era` would award now (links scored on flipped-tile icons, flipped tiles' VP). It is computed on a Copy of the state and costs microseconds.
  - Engine helper needed: `projected_scores(&GameState) -> [i32; 4]`. It exists implicitly as `score_era` on a copy; it needs a heap-free variant because `score_era` allocates a `Vec`.
- The critic output is `margin(Φ(s)) / S + NN(s)`.
  - In the Rail era late in the game, Φ is already close to the answer.
  - In the Canal era, the network learns "rail-era potential".
- With γ = 1 this is exactly potential-based shaping, so the optimal policy is unchanged. It is not a heuristic that leaks into the policy.
- **Stage 1 check:** critic explained variance by era and round, with and without Φ, offline on the pilot's stored games.

### Privileged critic: yes, isolated
- The critic may see the opponent's hand and face-down cards. It never sees future draws; the engine has no deck order to leak.
- These features enter **only** a critic-side embedding, concatenated after the public trunk. The policy path never reads them.
- Two value heads are trained:
  - `V_priv`: public trunk + hidden embedding. This is the PPO baseline.
  - `V_pub`: public trunk only. Used for calibration, explanations, and the search leaf value when searching from an information set.
- The gap `V_priv − V_pub` is a free interpretability signal: how much the opponent's hand matters in each position.

### Auxiliary heads (each with a wired target; Tzolk'in's `decomp` head never had one)
- Per seat:
  - final VP (absolute, /100);
  - Canal-end VP;
  - **final VP by source: links + the 6 industries (7 numbers)**;
  - final income level.
- 2p: P(win), as an auxiliary only, for reporting.
- The VP-by-source head is the interpretability workhorse: "the net expects 18 of its remaining points from cotton".
- **Engine need:** a `vp_src: [i16; 7]` tally on `Player`, filled in `score_era` and by the merchant VP bonuses. This needs a RULES_VERSION bump, though no rules change.

---

## 3. Observation, actions, network

### Observation (one fixed vector, seats relative to the mover, padded to 4 seats, ~2.5k inputs)
- **Board:**
  - 49 slots × [owner (relative, 4 + empty), industry 6, tile level/index one-hot, flipped, cubes];
  - 39 links × owner (relative);
  - merchant spaces × [kind, beer present];
  - coal and iron market counts, one-hot.
- **Derived connectivity**, one cheap BFS per seat over 27 locations. This matters for an MLP on a graph. Per location, per seat:
  - in-network;
  - connected to a merchant buying each good;
  - distance to the nearest unflipped coal;
  - beer reachable.
  - These are the features the engine already computes in `coal_candidates`, `network` and `bfs`.
- **Per seat:** money, VP, income space and level, spent this round, mat progress per industry (one-hot), link tiles left, hand size.
- **Cards:**
  - own hand counts (27);
  - **unseen-pool counts** = composition − public discards − own hand (27). This is exact public information, because discards are face up.
  - opponent hand size.
  - No recurrent memory. The observation is close to sufficient; the only missing piece is inference about the opponent's hand from its choices, which is minor. BrassZero's GRU memory is a cost I would not pay.
- **Phase:** era, round, actions left, position in turn order, deck size, player count one-hot.
- **Pending frame:** the top frame type one-hot plus its parameters: the slot or link being built, coal/iron/beer still owed, which sale is in progress, the shortfall amount. This is how the sub-decision gets its context.

### Actions: fixed canonical id space (~850 ids), masked softmax
| Step | Id layout |
|---|---|
| `Build{card,slot,ind}` | (slot, industry in that slot's icon mask) × **card class** {location card, industry card, wild location, wild industry}. Given slot and industry, the card class determines the card exactly: the location card is the slot's town, and the industry card is the one for that industry. So this is lossless. About 320 ids. |
| `Network{link}` | 39 |
| `Develop{ind}` | 6 |
| `Sell{slot,mloc}` | sellable slots × 5 merchant locations |
| `Discard{card}` | 27 |
| `CoalFrom` / `IronFrom` / `BeerFrom` / `RemoveTile` | slots (+ market, + merchant beer spaces) |
| Loan, Scout, Pass, Stop | 4 |

- **Why not a candidate scorer** (the external report's advice, used by all three Brass projects): our action space is anchored to a fixed board, the id space is under 1k, and Wingspan's fixed-logit head worked. A scorer costs one forward per candidate. Revisit only if per-location generalisation turns out to be the bottleneck (see the probe in §7).
- **Mandatory tests (the Tzolk'in N28 bug):**
  - `id(step)` is injective on every legal set across 100k fuzz states;
  - `decode(id(step)) == step`;
  - the collector's recorded id equals the step actually applied.

### Network
- 256-wide × 6-block residual MLP, about 1.5M parameters, the input layer dominating.
- Heads: policy (850), `V_priv`, `V_pub`, auxiliaries.
- Bigger nets showed no gain in either previous project. A 512 × 8 net is a stage 3 offline A/B on stored games, not a starting choice.
- **Player-count flexibility:** the encoder and id space are identical for 2–4 players. Each player count gets its own net, initialised from the 2p net (a user decision at D4).

---

## 4. Bootstrapping

- **From scratch.** No imitation of a heuristic, ours included.
  - Wingspan's rut-origin test showed that bootstrap habits persist through training.
  - Brass games always end (the deck runs out), so random play cannot stall, and PPO needs no prior to get signal.
  - Stage 1 tests this directly (A1 in §9).
- **Build a heuristic bot anyway, but only the one that is nearly free: Greedy-Φ.**
  - It enumerates every full action, playing sub-decisions greedily, and scores the result as `Φ-margin + a·income + b·money`, with a and b set by a quick grid search.
  - It takes about half a day. **Cap the effort at 1 day; no tuning beyond that grid** (Tzolk'in lesson).
  - Uses:
    - a floor check ("training works": beat it at > 90% by around i300);
    - a fixed absolute anchor that never changes;
    - the rollout policy for the stage 1 Q-separability proxy, alongside the pilot net.
  - It is not a yardstick past saturation.

---

## 5. Evaluation

### The yardstick
1. **Margin vs a frozen panel**, every 25 iterations, in the background with a pinned binary:
   - Greedy-Φ;
   - geometrically spaced frozen checkpoints (i25, i100, i400, i1600, …), each added once and never replaced;
   - the current champion.
   - Report mean margin with a 95% CI, plus win share as a secondary number.
2. **Search-amplified self**: the same net with 512-sim Gumbel, every 100 iterations, 200 pairs.
   - The gap between raw policy and search shows how much headroom remains in reach. If it shrinks to 0 while panel margins keep rising, the policy is absorbing search for free.
3. **Exploitability via a learned best response**, at decision points only, not continuously.
   - Freeze the champion and warm-start a PPO learner from it. Train it for 2 h against the champion only, then measure the paired margin.
   - Self-play can't saturate this measure, and it catches BrassZero-style drift (update 1919 was worse than 843).
   - It also tells us whether a remaining weakness is depth (search slope) or holes (best-response gain).
4. **Human anchor:** the user plays the champion in the viewer, plus a few manual games against the official app AI. This is not automatable, but it is the only real strength claim.
5. **External bots:** for 2p, none is usable; every Brass AI found is a 4p design. BrassZero 843 (Apache-2.0) could be a sandboxed 4p benchmark later. That is a D4 user decision, and it carries a rules-mismatch audit cost.

### Noise control
- **Common random numbers.** Each eval deal fixes:
  - the merchant layout;
  - the initial turn order;
  - **a pre-shuffled card permutation per era** (the Canal deck and the Rail deck).
  - Draws take the next card, so the same deal gives the same card sequence whatever the players do.
  - Each deal is played twice with seats swapped. The pair is the unit of analysis (paired bootstrap CI).
  - This needs an eval-only chance sampler. The engine's chance contract already allows it, since `apply_chance` takes an `Outcome`.
- **Pre-flight measures the variance reduction**: paired vs unpaired SD on 2,000 games. Sample sizes for each comparison follow from that number, not from habit.
- **Margin, not win share, is primary.** Win share saturates, as Greedy at 63/64 and Wingspan's rollout anchor at 0.9–1.0 both showed.
- **Report only on frozen binaries.** Each eval file has one writer. Each evaluation's CI is stored next to the binary hash.

### Gating
- PPO has no generation gate.
- **The champion** is promoted when its paired margin over the previous champion has a CI lower bound > 0 (400 pairs).
- The past-opponent pool holds every 10th net, as in Wingspan.
- If the panel margin drops 2 evals in a row with CIs excluding 0, the log flags **drift** and the supervisor pauses for the user. It does not auto-roll back.

---

## 6. Pre-flight checks (all before the first run longer than 2 h)

1. **Rules freeze.**
   - Settle ruling 6 (rail-link coal distance) with the user. First measure how often it matters: in a 100k-game fuzz, count states where the two readings give different `coal_candidates`. If it is under 0.1% of builds, pick one and stamp it.
   - Add `RULES_VERSION`, `CODEC_VERSION` and `ENCODER_VERSION`, plus a test that hashes `engine.rs`, `data.rs` and the encoder and fails if a file changes without a bump. Tzolk'in had the stamp and never bumped it.
2. **Codec tests** (§3): injective, round-trips, and the recorded step matches the applied step.
3. **Leakage tests:**
   - The policy observation is bitwise identical under `determinize(s, me)` for 10k states.
   - The policy logits are identical when the critic-only hidden inputs are scrambled.
   - `V_pub` does not read hidden inputs.
4. **Replay determinism:** 10k stored game logs re-simulate to identical final scores, and the re-encoded tensors are bitwise equal to the collector's.
5. **Target audit** on 10k random and Greedy-Φ games:
   - histograms of final VP, margin and VP-by-source;
   - S chosen so that clipping touches under 1% of games (Tzolk'in clipped 31%).
6. **GAE audit:** advantages computed per seat over its own decisions, on a hand-built 3-decision toy game where the answer is known.
7. **Measured throughput:**
   - random play, policy-only collection and update separately, so we know which side binds (neither previous project measured this);
   - games/h end to end at 1, 6, 12 and 14 threads;
   - every ETA in the logs uses these measured rates.
8. **Storage:** `brass/data → data.nosync`; any failed write is fatal; atomic `state.pt`. Ctrl-C once finishes the iteration, twice exits, and rerunning the same command resumes.
9. **Launch:** a launchd plist with caffeinate, and copy-paste start, stop (a STOP file) and status commands. The status command prints a progress bar, games/h, ETA, the last panel margins and drift flags. No dashboards, no scheduled refreshes, no overnight agents.
10. **Independent audit:** one fresh agent reads the collector and trainer and answers "does self-play do what we think" before stage 2. Its findings are treated as hypotheses, not facts.

---

## 7. Interpretability plan

The goal is to answer, with numbers and CIs, "which industries does it value, and how does it decide".

### A. Descriptive (free, from stored logs, tracked over training snapshots)
- By era and round:
  - action-type shares;
  - builds by industry × level;
  - develops (which tiles it skips past);
  - sells per merchant;
  - loan and scout timing;
  - link building order;
  - VP by source per seat.
- Compare winners vs losers, and early vs late checkpoints (does it shift from cotton to manufacturer as it improves?).

### B. Randomised natural experiments (the Wingspan 17lands method)
- **What is random:** the merchant layout (few layouts at 2p, so each one can be enumerated), the opening hand of 8 + face-down card, the first player, the Rail-era redeal.
- Regress final margin **and VP-by-source** on them. For example:
  - the value of an opening Coalbrookdale or Birmingham card;
  - how a "cotton at Warrington"-style layout shifts the share of the cotton strategy.
- About 400k frozen-net games: about 4–6 h of compute.

### C. Interventions (the strongest answer to "which industries it likes")
- **Industry ban:** forbid industry X for one seat (mask its Build ids), on paired deals. The margin loss is how much the agent's play relies on X.
- **Forced openings:** force the first 1–2 actions (e.g. "build cotton at a given town" vs "build coal at Coalbrookdale"), then let the net play on. The margin differences give an opening value table.
- **State edits:** at logged mid-game states, add or remove one flipped tile, one link, or £10. Use paired determinized rollouts to get the VP-margin value of each asset by era. This gives an exchange-rate table: how many VP a flipped Iron II is worth in the mid-Canal era.

### D. Per-move explanation (the viewer)
- For any decision:
  - the top-5 actions with probabilities;
  - `V_pub` after each one (one-ply lookahead);
  - the VP-by-source head before and after;
  - optionally, rollout Q-values with SEs, which are honest rather than the net's opinion.
- This answers "why", and "why not B", in game terms.

### E. Probes
- Linear probes on the trunk for plan labels taken from the future of the stored game:
  - "builds industry X in the next 3 turns";
  - "takes a loan this round";
  - "sells at merchant M this era".
- Plan probes that read high early in the Canal era mean the net carries a long-term plan. This answers the user's recurring "game-long strategy" question with data.

### What must be logged during training (cheap, all in the game record)
- Seed, versions, net id per seat.
- The chance-outcome stream and canonical action ids. These let everything be re-simulated.
- A u8-quantised probability of each chosen action.
- `V_pub` at each round start, for calibration curves.
- A per-game summary row:
  - per seat: final VP, VP by source, money, income, loans, scouts;
  - builds by (industry, level, era);
  - sells by merchant.
- Per iteration in `log.jsonl`:
  - entropy by decision type (Act vs sub-decisions);
  - value EV by era for both V heads;
  - action-type and industry shares;
  - KL, clip fraction, collection and update seconds.

---

## 8. Storage budget

| Item | Format | Size |
|---|---|---|
| Game logs | Binary rows: header (seed, versions, seat nets, deal) + interleaved u8 chance / u16 action ids + u8 probabilities. zstd shards of 10k games | ~250–400 B per game → **5M games ≈ 1.5–2 GB** |
| Per-game summaries | Parquet, zstd | ~60 B per game → 0.3 GB |
| Training tensors | Per iteration, temporary: written by the collector, deleted after the update (as in Wingspan) | 0 persistent (~1 GB transient) |
| Checkpoints | fp16 safetensors (~3 MB); every 10th iteration + panel + champions | ~0.5–1.5 GB |
| Optimizer state | `state.pt`, latest only, atomic | ~20 MB |
| Eval and diagnostic results | JSONL with binary hash | < 0.1 GB |
| Interpretability collection (400k frozen-net games + interventions) | Same game-log format | < 0.5 GB |

**Total for the 2p campaign: about 3–5 GB.** Each later player count adds 2–5 GB. Nothing is deleted without asking. Storing actions makes keeping everything affordable, so offline A/Bs on encoder, net size and critic variants stay possible for the life of the project.

---

## 9. Staged plan

Compute numbers are estimates. Stage 1 replaces them with measured rates. My planning guess for policy-only 2p collection is **60–150k games/h** (Wingspan 2p: ~165k/h end to end, but Brass has ~140 decisions per game and a larger input).

### Stage 0 — decisions with the user (no compute)
**D0. The user decides:**
- the end goal: 2p strength only, or 2p then 4p? An interpretability deliverable, e.g. an industry/opening report?
- ruling 6 (after the frequency measurement);
- whether search is allowed in the final playing agent;
- whether a BrassZero 4p benchmark is wanted later (only matters at D4).

### Stage 1 — infrastructure and cheap tests of the risky assumptions (≈1.5–2 days build, ≈8 h compute)
**Build:**
- engine additions: `projected_scores`, `vp_src`, the eval chance sampler, version stamps;
- the codec and encoder;
- `brass_ppo_collect` (Rust, batched CPU inference) and `ppo.py` ported with flags;
- game-log writer and replayer;
- Greedy-Φ;
- the Gumbel `Act`-level search (eval only);
- panel eval;
- the status command.

**Then all §6 checks.**

**Pilots:** one run at a time, each with the whole machine.

| # | Riskiest assumption | Cheap test | Pass criterion |
|---|---|---|---|
| A1 | PPO from scratch escapes degenerate play (pass/loan spam) | 2 h pilot, Wingspan port verbatim | Pass share < 5% by i100. Mean VP rising. Beats Greedy-Φ (CI > 0) by about i300 |
| A2 | The Φ-residual critic helps | Second 2 h pilot with the Φ flag on, same seeds, compared at equal games. Plus offline critic EV by era on the stored games | Adopt Φ if panel margin is ≥ A1's (paired, at i200) and critic EV in the Canal era is higher. Otherwise drop it. Either way it's logged |
| A3 | Search might matter (decides how much to invest in stage 4a) | Q-separability proxy on 500 states of the pilot (§1) | Ratio reported; the switch rule as pre-registered |
| A4 | The throughput estimate is right | Measured | games/h, collection vs update share |
| A5 | Paired deals cut noise enough for affordable evals | 2,000 games paired vs unpaired | Variance-reduction factor → eval sample sizes |
| A6 | The design is player-count-flexible | 30 min 4p smoke run on the same binaries | No crash, learning visible, every test passes at n = 4 |

**D1. The user approves:**
- the stage 2 recipe (Φ on or off);
- S;
- the eval sizes;
- the launch command.

### Stage 2 — main 2p PPO run (24–48 h, whole machine, launchd)
- Expect about 2–5M games.
- The anneal starts when the panel margin is flat for 3 evals. This is the supervisor's rule, recorded in the log. "Said it started" is not good enough (the ppo4 lesson).
- Stop at the plateau or at 48 h.

**D2. The user decides** to stop, extend or anneal, on the status output.

### Stage 3 — plateau diagnosis on the frozen champion (≈8–12 h compute)
- Search slope (32 / 128 / 512 sims, 400 pairs each).
- 2 h best-response exploitability.
- Handover by era: 512-sim search plays the Canal era only, then the Rail era only, which locates the gap.
- `V_pub` calibration on off-policy games: Greedy-Φ, old checkpoints, search games.
- Offline A/Bs on stored games: 512 × 8 net; drop the derived connectivity features.

**D3. The user chooses** among, with numbers attached:
- **4a**, the hybrid (search slope ≥ +4);
- **4b**, league / PFSP exploiters (best response > +8);
- **4c**, PPO continuation plus play-time search (both small).

### Stage 4 — the chosen improvement (2–4 days)
- One change at a time. Each is compared at equal wall-clock against continuing the stage 2 run.
- Revert rule as in §1.

### Stage 5 — interpretability deliverables (≈1 day compute + analysis)
- §7 A–E on the champion: 400k-game natural-experiment collection, ban and forced-opening interventions (about 2k pairs each), the exchange-rate table, probes, and the viewer explanations.
- The scripts are re-runnable when the net improves.

### Stage 6 — 3p / 4p (D4: the user picks the order; 2–4 days each)
- Per player count: warm-start from the 2p net vs from scratch, as a 2 h paired pilot. Then a main run.
- The 4p reward A/B (mean vs best other). Plackett-Luce over the panel for 4p ratings.
- Optional BrassZero sandbox benchmark (D4).

**Total to a strong 2p agent with an interpretability report: about 6–9 days wall-clock**, of which about 4–5 days are unattended compute.

---

## 10. Where I disagree with the reports

1. **"Brass has hidden hands and random draws, so its fit is closer to Wingspan"** (`lessons_history` §3.2, §7.3). I think this is wrong in the way that matters.
   - In Brass the discards are public. The engine keeps them as face-up counts, so the unseen pool is known exactly.
   - The board and the markets are public and deterministic. Turn order is set by spending, not chance.
   - Most outcome variance should come from decisions, not draws. That favours search, as in Tzolk'in.
   - I still start with PPO, but I **measure** this in stage 1 (A3) instead of assuming it, and pre-register the switch.
2. **Candidate-scorer actions** (`lessons_external` §2.6, and "all three Brass projects converged" on them). Convergence among projects that also plateaued is not evidence. A fixed board-anchored id space under 1k is cheaper and matches what worked in Wingspan. Keep the scorer as a fallback.
3. **Bootstrapping by heuristic imitation** (`lessons_external` §2.6, §5.3). That advice is for search-from-scratch. With PPO, there is no degenerate-search problem, and imitation imprints habits (Wingspan `c3a-rut-origin`). Use the heuristic as an anchor only.
4. **Deleting per-iteration games** (the Wingspan `ppo.py` practice), and the reports' framing of storage as zstd'd tensors (`.wsz`). Store action logs instead.
   - They are 100× smaller than even compressed tensors.
   - They are encoder-independent, which turns every encoder or net question into an offline A/B.
   - They make §7 possible after the fact.
5. **"Throughput is the decisive variable"** (`lessons_repo` §1.2) is a Wingspan-specific finding, from a game where search targets were mostly noise (Q gap/SE ≈ 1). I'd treat it as a hypothesis for Brass. A3 tests it in an hour.
6. **Win-share / Plackett-Luce ratings as the main 2p metric** (`lessons_external` §1.6). For 2p, paired margin with CIs has more statistical power. Keep PL for 4p.
7. **Recurrent memory / GRU over public events** (BrassZero). Not needed: the state is near-Markov given public discards. It adds cost and makes the encoder harder to audit.
8. **`lessons_repo` §4.3** suggests auxiliary era-split and source-split targets "if wired". I'd make the VP-by-source head mandatory. It is the cheapest path to the user's interpretability goal, and it needs a 7-number tally in the engine now, before any data is generated. Adding it later means the stored games lack it. Replaying regenerates it, but only if the engine tally exists.
9. **Measuring search slope only "on the PPO net"** (`lessons_repo` §4.2). Agreed that the definitive test is on the plateaued net, but the Q-separability proxy costs an hour and can redirect build effort 2 days earlier.
10. **Multiple simultaneous pilots / seeds.** I agree with "one main run gets the whole machine" and would extend it: stage 1 pilots run one after another, even if that costs half a day, because concurrent runs confounded every Wingspan comparison.
