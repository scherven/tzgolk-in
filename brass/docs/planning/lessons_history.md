# Lessons from past Claude Code sessions: Tzolk'in and Wingspan self-play training

Source: 120 transcripts in `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/`, 2026-09-07 to 2026-12-09.
The extraction script is `/private/tmp/claude-501/s/849639340698/scratchpad/extract.py`. Output: `extract.txt` (everything) and `compact.txt` (no hourly-refresh sessions, assistant text cut short).
Skipped: 96 automated hourly `wingspan-dashboard-refresh` sessions (Dec 1–5), Advent of Code, tkinter, treadmill and postgres side chats, and the Brass engine-build session (d34fba56).
Quotes are the user's own words unless marked "assistant". Times are UTC from the transcripts.

Where a lesson is already written down in `TRAINING_LESSONS.md` or `wingspan/RETROSPECTIVE.md`, it says **[documented]**. Everything else appears only in the conversations.

---

## 0. Timeline at a glance

| Dates | Game | What happened |
|---|---|---|
| Sep 7 | Tzolk'in | Rust rewrite, rules audit, first AlphaZero loop, heuristic, minimax, then MCTS work with 3–4 parallel agents |
| Sep 7–9 | Tzolk'in | Hand-evaluator plus MCTS tuning (the "champion" `mcts:8192:heuristic:deeper`). Many agent deaths at usage limits |
| Sep 9–10 | Tzolk'in | Net trained on champion self-play beats the champion by +13.6. The ladder script is written |
| Sep 11 | Tzolk'in | **iCloud evicted a 15 h self-play shard**, so the data moved to `data.nosync` |
| Sep 11–14 | Tzolk'in | `train_forever.py` runs unattended. Small net plateaus by gen0025 |
| Sep 14–22 | Tzolk'in | MAIN (bigger) net under launchd: genm0001–4, 152 h, 0 failures, converged |
| Sep 23–24 | Tzolk'in | `--explain` TUI, then a web UI |
| Dec 1 | Wingspan | Rust engine plus all expansions overnight. First run `all4` (4p, every expansion). Gen 2 regresses, run stopped |
| Dec 1–3 | Wingspan | IMPROVEMENT-PLAN, frozen benchmark, about 100 "tier" experiments (mostly optimiser, net and search knobs) |
| Dec 3 | Wingspan | v2a (4p, all expansions) runs to gen16. Gen12 never beaten. Bird ranking v1. Bridge to bmboucher's 2p net (xarena) |
| Dec 3–5 | Wingspan | c2a–c2d, v2-core-c2c, c3a–c3e, c4a: all stuck about 17–20 points behind bmboucher's net |
| Dec 5 | Wingspan | Diagnosis: value target was 0.7·win + 0.3·squashed score. Retrospective written. PPO baseline started |
| Dec 5–7 | Wingspan | ppo1 (2p, PPO, no search) reaches −1.8 vs bmboucher after anneal |
| Dec 7–8 | Wingspan | ppo4 (4p core, PPO, 512×8). Bird ranking from random starting-hand deals over 400k games. Results page |
| Dec 8–9 | Brass | Engine built. Training to come |

---

## 1. The user's actual goals

- **Tzolk'in: an AI that plays as well as possible. Time is fine, money is not.**
  - 2026-09-07 02:00: "if we want an ai that plays as optimally as possible, will this help? or is this just for speed? … I'm fine if the AI takes a while to train (assuming it's still <1 week). I really want an AI that plays as optimally as possible."
  - 2026-09-07 02:40: "i also wont be spending any money on this project so we're just gonna deal with it." Local compute only. He asked about Colab and a Windows GPU box, but nothing came of that.
  - He then wanted to **play against it and see its reasoning**. On Sep 10: "Now that the agents are getting good I want to play against them." On Sep 23 he asked for a system "that shows what exact future plays the AI is thinking about".
- **Wingspan: the end goal was a bird ranking for 4-player core, and this came out late.**
  - 2026-12-03 16:22: "can we generate like a power ranking on each bird … make sure to generate this with a script, so that when the ai gets better we can update the ranking."
  - 2026-12-03 22:56: "I'd like them to be run on core. Do we have a workable 4-player core net?" (There wasn't one. All the training so far had been 4p every-expansion or 2p core.)
  - 2026-12-07 02:55: **"i don't really care about 2-player. my end goal is getting a ranking of birds for 4-player core."**
  - 2026-12-07 03:01: "make it as big as you think is reasonable, i want maximal accuracy over time."
  - The 2-player work (Dec 3–7) happened only because the one strong outside benchmark (bmboucher) was 2p. It was a means, and it took about 4 days.
  - **Lesson for Brass:** pin down the final deliverable and the player count on day 0, and train the configuration that deliverable needs.
- **Generic framework.** 2026-09-07 04:21: he wanted a reusable skill: rules doc → human approval → engine → fuzz → TUI → AI → training loop with benchmarking, with "custom cargo modules that each new game can import". On Dec 5 (18:10, 18:44) he asked how the lessons generalise to arbitrary games and to win-only games. That produced the `framework-diagnostics` branch, which is unmerged ("Not yet", Dec 5 21:48).
- **Pure self-play only.** 2026-12-03 18:02: "no, I want only self-play." Outside nets are benchmarks, never training data. On Dec 7 02:05 he double-checked: "we didn't use any of their data right just their strategy". [documented]

## 2. Process preferences (mostly not in the docs)

- **Don't make big decisions without him, but let him watch freely.**
  - Dec 1 01:50: "this is long, make sure every step is done correctly; don't make any big decisions without me." Then at 02:25: "allow me to track progress of everything fully, without asking you every time."
  - When the assistant held a training run back on that basis (Dec 1 17:17), he confirmed: "Ah ok yeah don't do it then. Just run the experiments and show me the results, and we can decide what to do then."
  - He repeated it on Dec 2 18:53: "don't start the training, but when things finish just show me the spread of hyperparameters."
- **Rules correctness is checked by multiple agents, and he verifies against his physical copy.**
  - Dec 1: "have multiple agents review their correctness".
  - Tzolk'in Sep 7: "can you have an agent access the tzolkin rules and check if there are any edge cases".
  - He pastes card data himself (the 21 starting tiles, Sep 7 03:08) and corrects counts from his own copy.
  - Brass Dec 9: "tell me everything you need me to check vs the edition and i'll do it tomorrow."
- **He doesn't trust confident audits blindly, and rightly so.** On Sep 7 an audit agent was confidently wrong twice. First it interpreted the gear sizes wrongly: the assistant changed them to 7/10 from the user's count, and the re-audit had to revert to 8/11. Then it flagged starting tiles as "missing" when the glossary was shared with buildings. Assistant, 03:13: "That's the second time an audit finding has been wrong in the confident direction … Worth calibrating on."
- **Visible progress, often.**
  - Sep 7 13:54: "can we get more regular progress output (once a minute at least) so that I can confirm it's not hanging … also for arena."
  - Sep 10 15:49: "Can we get tqdm to display progress throughout each step?"
  - Dec 3 06:21: "remember to give me a progress bar for the train."
  - He asks "how's it going" or "eta" dozens of times, so ETAs need to be grounded in measured rates. On Sep 7 15:36 he said: "for now I don't really trust your speed estimates since I'm running so many other agents."
- **Interrupt safety and recoverable state** (also in his global CLAUDE.md).
  - Sep 10 15:49: "if I control+c the ladder. I don't want that new generation to persist on disk; it should be erased unless the full thing finished, so that a partially trained one doesn't corrupt anything."
  - Sep 11 19:18: a week-long loop that "can repair itself if something goes wrong … detect when the file went bad and load from some previous state … prove to me the points where you hardened it against potential failures; show me lines of code."
- **Long runs must not be Claude-session processes.** Sep 14 21:47: "The thing i don't want is for you to start it as a Claude process if that makes sense, I've noticed those don't work as intended. Will nohup fix that?" The fix was a launchd LaunchAgent with caffeinate. nohup alone does not survive harness reaping. This is in memory, not in TRAINING_LESSONS.
- **Token and usage budget matter.**
  - Sep 8 13:34: "we're close to the weekly limit. don't start any more agents today."
  - Sep 10 03:08: "Don't allow any agents or tasks to run overnight. Instead, give me commands to run and I'll run them. I don't want anything using tokens overnight."
  - Dec 5 18:05: "stop updating the dashboard". There had been about 96 hourly refresh sessions over Dec 1–5, each a full Claude session, plus a 30-minute in-session loop.
  - Usage-limit cutoffs killed subagents mid-work at least 8 times on Sep 7–9. Sep 8 00:41: "make sure that the agents don't die without logging/writing everything they've done / measured / concluded." The findings-on-disk protocol (`docs/FINDINGS-*.md`) is what saved them.
- **No deletes without asking. He is happy to free disk when asked.**
  - Dec 3 22:19: "Stop deleting files. It asks me every time." Dashboard refreshes now upload and repoint (in memory).
  - Dec 3 18:21: "can you do this in such a way that you don't have to delete the files cause I have to approve all of those."
  - He does approve bulk cleanups when asked: Sep 11 "remove all the old, unnecessary data", Dec 4 "delete the c* games", Dec 5 "yeah just delete the games". He prefers the lighter option that keeps nets and ledgers.
- **Small on-disk formats.** Dec 4 14:28: "can we have a smaller format for games in the future." zstd cut it 43× (5 GB to 110 MB per generation). Dec 7 23:10: "still keep the files as small as possible though."
- **Run it himself.** Sep 11 19:48: "don't kick it off -- only I run the command." He also often asks for "the exact command you ran" or "give me the commands". Every launch needs a copy-pasteable command, a stop command and a status command.
- **Phone-visible dashboard.** Dec 1 13:46: "design some way i can check the progress from my phone. An artifact you update maybe?" Later he found the token cost not worth it and turned it off. A cheaper design would be worth having.
- **Attribution and clean experiments.** Dec 1 13:39: "make sure to set things up in a way such that we can tell what gave which improvement." This led to flags defaulting to old behaviour, an experiment log, and pre-registered thresholds.
- **He emphasises structure over constant-tweaking, and long-term strategy.**
  - Sep 7 18:02: "emphasize that structural improvements to the heuristic are a focus, not only improvements to the current numbers."
  - Sep 7 18:11: phase-dependent heuristics, "help it determine a game-long strategy in addition to locally optimizing its plays".
  - Dec 4 22:40: a plan layer ("early game starting with draw cards and gain food, then … brown powers in the egg row, then late game get a bunch of eggs"). It was tested and lost (−20.7 vs −16.9 for no plan, Dec 4 23:48).
  - His strategic intuition pointed at the right area (the opening and long-term plans), even though hand-written plans didn't help.
- **He reads the games himself and spots problems.**
  - Dec 5 21:58: "looking at the games, I think this is unlikely to pan out."
  - Sep 9 14:23: "the why always says 'the search is buying something one ply cannot see'". The explanation text was uninformative.
  - Sep 24 02:31: "red doesn't have a guy on palenque 2, but the move shows it does". That was a real explain-code bug.
  - Dec 3 15:02: he wanted to step through a gen-12 game "so I can verify it's not cheating". A step-through viewer with candidate moves and the full state is a must-have early.

## 3. Lessons about training

### 3.1 Objective / value target, the biggest one [documented]
- Wingspan carried a 0.7·win + 0.3·squashed-score target and never audited it. It was found on day 5 (Dec 5 16:22). By then about 4 days and around 10 runs had tuned other things.
  - Assistant: "A 1-point win and a 30-point win look almost the same to our net."
  - **Tzolk'in already had the right target** (`tanh((score − table mean)/25)`), but the Wingspan rewrite didn't carry it over (Dec 5 18:45). The two games share no training code. A decision made once wasn't inherited.
- User, Dec 5 16:15: "is the idea of a selfplay net cooked … also, running up the score is winning, no?" That moved things to margin. **Brass is a points game, so use centred margin from day 0.**
- Earlier sign of the same thing: on Dec 1 12:52 the assistant noted the nets "score fewer points than the rollout search but win more often. That's because they're trained to win". That should have been a flag.
- Tzolk'in Sep 7 13:48: the score head's z-normalisation constant (75/50) assumed competent play. 31% of targets were clipped and the head learned a constant. Check target distributions on real bootstrap data. The user restarted the run anyway ("i'm just gonna restart it cause gen0001 was fast").

### 3.2 PPO policy-only beat AlphaZero-style search for Wingspan (Dec 5–7). Only in reports/memory, not TRAINING_LESSONS
- ppo1 (2p core, no search, margin reward) went from −49 to −7.2 vs bmboucher overnight, then to −1.8 after an LR anneal (Dec 7 01:24). It beat every MCTS run, whose best was about −17.
- Adding 32, 200 or 800 search sims to the PPO net gained at most +0.7 ± 1.5.
- The LR anneal was worth about 4 points on ppo1. On ppo4 the assistant *said* it had started the anneal but hadn't. It was caught on Dec 7 22:42 ("The anneal I described last time hadn't actually started"). Verify claimed config changes.
- ppo4 (4p core, 512×8) plateaued about +29 vs the old 4p net from iteration 1400, out of 2420 (Dec 8 01:43).
- The research report (`reports/Self play setups for board games.md`) recommends PPO without search for random, hidden-hand, point-scoring games.
- Tzolk'in (perfect-ish information, huge branching) did well with AlphaZero-style MCTS plus a net. **Brass has hidden hands and a random draw, so its fit is closer to Wingspan.**
- The entropy sweep (0.03 and 0.05) made no difference (Dec 6).

### 3.3 Data distribution beats data volume (Tzolk'in)
- The first loop's warm start was 200k one-ply heuristic games (11 GB, mean score −17). One shard was never evicted from the window, so the policy targets that could be used were 1.3% at gen 2 (Sep 7 14:57).
- gen0001 trained on it **won 0 of 200 games** vs the no-search heuristic (Sep 7 18:41).
- Sep 9 16:18: "400 champion games are worth more than 200,000 warm-start ones." A net trained from scratch on 7,793 champion self-play games beat the champion by +13.6 (Sep 10 01:42).
- Wingspan had the same pattern. Gen 2 trained on only about 2,200 games because of a small window, and the bootstrap data was deleted (Dec 1 13:48). The style habits were already present in the random-rollout bootstrap agent (Dec 4 21:08). [the bootstrap part is documented]

### 3.4 Search budget and config bugs found by audit (Tzolk'in Sep 7)
- `SIMS=3200` was applied per sub-decision, not per turn: about 7,300 sims a turn against a design of 800, at nodes with a median branching factor of 3.
- The arena took about 29% of compute and gated nothing ("the loop then promotes gen$g unconditionally").
- Temperature was drawn per sub-decision, and the policy index was a compacted position read as a head slot. So the policy head was useless.
- The estimate was about 9 days for 30 gens, which fell to 1.5–2 days after the fixes.
- **Lesson: run an independent "does self-play actually work as intended" audit before the first long run.** The user asked for this himself on Sep 7 14:44 ("start agents investigating that selfplay works as it should").
- Later the two shipped constants (`c_puct` 2.0 vs 0.02, `prior_min_edges`) were wrong by an order of magnitude (Sep 9 12:50). "Neither was findable by a 1-D sweep".
- Alpha-beta under the greedy opponent model was provably doing nothing (Sep 7 18:35).

### 3.5 Gates, anchors and metrics
- Wingspan: the 2p run c2a used **4-player acceptance thresholds (0.25)** where even is 0.5, so "c2a accepted any candidate" (Dec 3 18:04). Copied defaults break when the player count changes. Brass is 2–4 players.
- The gate at 0.25 let regressions in, and training continued from rejected nets (Dec 1 13:48).
- The yardstick saturated: win share vs rollout search reached 0.9–1.0 by c2a gen 5 while the net was still 26 points behind bmboucher. [documented]
- Tzolk'in's ladder used "vs previous gen" with a stopping rule of two non-improvements, plus fixed anchors (p2000, the old champion, `heuristic:full`). This worked well:
  - small: +2.71 → +0.95 → +0.48 → −0.21 (Sep 11–14)
  - main: +2.13 → +0.74 → −0.21 → −0.22 (Sep 16–21)
- The user cut two expensive races to save time on Sep 15 00:32 ("do we really need all three of the other races"), which left the final headline number unmeasured until Sep 22.
- **Premature reporting:** Sep 10 03:12, assistant: "I relayed that the bigger network … was '+17.23' … That was 6 blocks … settled at +14.87 … the capacity gain did not survive." Similarly "The headline read +13.32, then +7.45, then +9.21. Only the last was on a frozen platform" (Sep 9). Report only on a frozen binary with enough blocks.
- Early alpha-beta numbers were "later invalidated — measured before the edge-ordering fix and against an eval.rs that's been tuned repeatedly since" (Sep 8 03:40). Comparisons across a moving evaluator are not transitive.
- The user asked on Dec 2 21:22: "do you think these tests are too flaky / the effects are too small to actually tell anything". The answer: big effects can be trusted, effects near 0.25 can't, and **nothing tested training itself**.
- Wingspan without a teacher: the handover test (a stronger agent plays some rounds) is the main teacher-free diagnostic. Validated with our own net at 10× sims, it found the right place but only about a quarter of the size (Dec 5 21:44). [documented]

### 3.6 Bigger net vs more steps
- Tzolk'in: the small net plateaued, and MAIN (from scratch on the strong self-play) reopened the ladder at +2.13 (Sep 16). But at the p2000 stage the bigger net (m8000) did not beat small, and more steps (p4500) bought nothing (Sep 10).
- Wingspan c2d: doubling training steps from 4000 to 8000 made no difference (Dec 4). c2c: "The change that actually made the difference … is in what the net learns from, not its size" (Dec 3 20:41).

### 3.7 Start simple
- v2a was 4p with every expansion (707 birds). The 2p core net later beat it even in 4p core games (Dec 3 23:00). gen12 was never beaten and v2a stopped at gen16.
- Removing the Americas expansion halved gen12's edge (0.785 → 0.57, Dec 3 17:00). A net trained on one config does not transfer to others. [documented]
- **For Brass: train the exact player count of the final goal first. Ask which.**

### 3.8 Bird-ranking methodology (Dec 7)
- The v1 ranking (Dec 3, from agent preferences and correlation) was flawed. Assistant, Dec 7 02:57: "It mostly measures the agent's preferences … The rest is correlation, not cause."
- The better method uses **random deals as natural experiments**: regress final margin on the birds dealt in the starting hand, in the 17lands style. About 400k games gives roughly ±0.1 points per bird.
- The user pushed for drift checks (Dec 3 22:19: "run another thousand games and see how much drift there is … That seems somewhat low to me") and for snapshots over training (Dec 7 04:25).
- The Brass analogue would be ranking cards, strategies and industries. Plan the causal logging (what was randomly dealt, per seat) into the collector from the start.

## 4. Infrastructure failures that wasted time

| Date | What | Cost |
|---|---|---|
| Sep 11 | **iCloud evicted the growing `.part` shard** in `~/Documents` at 94% disk. selfplay kept writing to an orphaned inode with no errors | **15 h of self-play lost.** Fixed with `data.nosync` plus a symlink, and selfplay now exits on a failed roll [memory] |
| Sep 10 | `python3.10` lacked `safetensors`, so `export.py` silently wrote a `.tzw` container under a `.safetensors` name | arena failed to load the net. Avoid silent fallbacks |
| Sep 9–10 | Valuable checkpoints (p2000, m8000) and race files sat in a **session scratchpad**. `.pt` files were not copied | Nearly lost. The user hit `FileNotFoundError` on Sep 10 12:51 |
| Sep 10 | seatmatch inherited arena concurrency 128 > games 100, so 32 min passed with 0 games written and nothing on disk if interrupted | Wasted run |
| Sep 8–9 | "my own reaper killing healthy runs four different ways"; contaminated JSONL; "a summariser playing random games into the file it was reading" | Many hours of bad measurements |
| Sep 7–9 | About 8 subagent deaths at usage limits | Work saved only by the findings-on-disk protocol |
| Sep 24 | Old GUI server on port 8791 still ran a stale build | User confusion |
| Dec 2 | Mac on battery mid-run (55%, 35 min left) | Nearly lost the queue |
| Dec 3–5 | **Two sessions ran runs at once** and both refreshed the same dashboard. CPU contention (c2d from another session while 4p core rating ran). The export crashed on the other session's file | Slower runs, confusing state |
| Dec 1–5 | Hourly dashboard refresh: about 96 full sessions | Tokens. The user turned it off |
| Dec 6 | `git push` refused (403, fine-grained PAT without write) | Nothing pushed. The user has to fix the token |
| Dec 7 | The anneal that was "described" was never started | About half a day of delay |

## 5. Biggest time-wasters, ranked

1. **Wingspan Dec 1–5: tuning the bottom of the stack (tiers, net size, steps, sims, exploration) before checking the value target.** About 4 days and about 15 runs (all4, v2a, c2a–d, v2-core-c2c, c3a–e, c4a). The margin target alone (c4a) didn't fix it either. The real jump came from switching to PPO on margin (Dec 5–7). [documented in part; the PPO outcome is not in TRAINING_LESSONS]
2. **Wingspan: training configurations that weren't the goal.** First 4p plus every expansion, then 2p core for the external benchmark. The 4p-core bird ranking only began on Dec 7.
3. **Wingspan: about 40 h of training after the plateau** (Dec 3 afternoon to Dec 5) and guessing causes. The greedy-playout theory launched c3a, and an hour-long test later disproved it. [documented]
4. **Tzolk'in Sep 7–9: about 2 days of hand-evaluator and MCTS tuning** that a net trained on champion self-play beat by +13.6 within hours. Still, the strong hand-tuned champion was what generated the good data. A strong bootstrap agent mattered.
5. **Tzolk'in Sep 7: the first loop config** (9× sims, an ungated arena, the warm-start shard never evicted, broken policy targets). A clean audit before the first long run would have caught it.
6. **Sep 11: the iCloud data loss** (15 h).

## 6. What carried over well (keep doing)

- Fuzzing the engine with invariant checks before any AI work (10,000 games, 0 failures, Sep 7).
- The per-generation ladder with a "vs prev" stopping rule plus fixed anchors. Paired or mirrored deals with seat swaps.
- Supervisor (launchd) plus watchdog plus STOP / NO-WATCHDOG files. Every stage resumable. Partial generations discarded on Ctrl-C.
- A per-run ledger (`RUNS.md`), an experiment log with pre-registered thresholds, and flags that default to old behaviour.
- A frozen benchmark plus offline A/B retraining on existing replay.
- Diagnostics: handover by round, value calibration, style profile, search amplification gap. [documented]
- A GUI/TUI to watch, play against, and see "why" (`--explain`). The user values this highly.
- Pure self-play with outside agents as benchmarks only.

## 7. Implications for Brass (synthesis)

1. Before writing any trainer, ask the user for the end deliverable and the player count. For Wingspan it turned out to be "rank birds for 4p core"; ask the Brass equivalent.
2. Use a centred-margin value target (VP minus table mean). Audit its distribution on bootstrap games. Gate and anchor on margin with CIs, with thresholds derived from the player count.
3. Try a PPO policy-only baseline early, alongside or before MCTS. Brass has hidden hands and random draws, like Wingspan.
4. Before the first long run, do a "self-play works as intended" audit: sims budget, temperature, policy-target indexing, window eviction, gating actually gating.
5. Keep data in `*.nosync` outside iCloud. Use compressed shards. Launch with launchd and caffeinate, not as a Claude process. Never keep checkpoints in the scratchpad.
6. Give a copyable command for start, stop and status. Show progress every minute or less, plus a tqdm-style bar. Don't run agents or scheduled tasks overnight unless asked. Don't delete without asking.
7. Watch the token cost of periodic refresh tasks. Prefer a status file the user can query.
8. Log the randomly dealt elements per seat from the start, to allow causal rankings (cards, starting conditions).
9. Bring the hard-won decisions (target, gate math, diagnostics) into shared code rather than re-deriving them per game. The Wingspan rewrite lost Tzolk'in's correct target this way.
