# Shared brief for the "next bridge run" investigation (2026-12-21 evening)

## The user's questions
1. Can any more parts of the process be made faster?
2. What worked and what didn't in the "bridge" run (joint draft -> build -> play)? Is training all three parts together
   smart? How do we keep feeding feedback between the parts so it learns as much as possible? How extensible is it, and how
   extensible can it be made? Bigger nets, more training, or is a paradigm shift needed? If we're compute-limited, think about that too.
They want agents to think AND run experiments. The answer has to rest on measurements, not opinions.

## The project
Repo: /Users/simonchervenak/Documents/GitHub/tzgolk-in (bash resets its folder between calls sometimes: use absolute paths).
- mtg/            Magic draft + build + play AI. Rules engine: phase-rs, a Rust checkout at mtg/phase.nosync (branch tzgolk/base).
- mtg/ai/src      game layers (draft.rs, build.rs, play.rs), encoders, deck_model.rs (scorer), net_agent.rs
- mtg/room/src    draft room, heuristic agent, phase agent, event records
- selfplay/src    game-agnostic Rust: runner.rs (batched games), search.rs (Gumbel root search), nn.rs (CPU inference), cli.rs (collect/arena/...)
- selfplay/train  PyTorch: ppo.py, expert.py (search-guided), model.py (the net), shards.py (load training shards)
- mtg/tools       bridge.py (cycle driver), scorer_gen.py, scorer_fit.py, draft_eval.py, play_ladder.py, bridge_final.py, ...
Read first (short): mtg/BRIDGE_FINAL_REPORT.md, mtg/NEXT_BRIDGE_IDEAS.md, mtg/PLAY_NOTHING_REPORT.md, TRAINING_LESSONS.md.
Design docs if needed: mtg/BRIDGE_RUN.md, mtg/REWARDS.md, mtg/TRAINING.md, mtg/DESIGN.md.

## Data on this Mac (all under mtg/data.nosync/)
- runs/bridge-play/  the play PPO run: nets/iNNNNN.safetensors every 10 iterations 0..1960, log.jsonl (one row per iteration), eval/, games/, state.pt, config.json
- runs/bridge-draft/ the draft PPO run: nets/ every 10 iterations up to 3890 (final accepted drafter: i03080), log.jsonl
- runs/bridge/       the cycle driver's log.jsonl, decisions.jsonl, decks/current.jsonl (51,200 decks by the final drafter)
- bridge/cycles.jsonl, bridge/gen/ (label batches: decks.jsonl, pools.jsonl, games.jsonl, results.jsonl), bridge/s*.json (fitted scorers), bridge/gates/, bridge/final/ (final eval)
- scorer/gen-a-mac/  71 earlier label batches (decks + about 900k games played by gae08)
- bridge/phase0/     today's Phase 0 tests: departures.md, self-*.json, ablate.json, sims-*.json, dep/ (600 games with searched decisions)
- runs/play-expert/  mirror of the search-guided run on the PC
- lab/sp-c08/cNNN    (being generated now; 20 chunks of 1,000 games) plain self-play by the final play net "c08" = runs/bridge-play/nets/i01960.safetensors at
                     temperature 1. Load with selfplay/train/shards.py load_iteration(dir, spec); spec in lab/sp-c08/spec.json. A chunk is finished when it has a `done` file.
Names: gae08 = the play net the run started from (bridge-play i00000 is it). c08 = final play net. The pretrained pick net = pretrain/fdn-pick.

## Established tonight
- Play PPO's plateau was a pure random walk: weight distance between checkpoints grows exactly as sqrt(iterations) from i1060 to i1960
  (10 its: 8.98, 460 its: 60.3, 900 its: 85.0; sqrt scaling predicts 60.9 and 85.2). LR was constant (3e-4), 1,000 games/iteration, KL about 0.019/iteration, strength flat.
- Search-guided training (play-expert): a round of 1,000 games with 10% of decisions searched takes 2,400 s to collect and 3 s to train. Rounds 0-6 are flat vs c08.
- Profile of a search: the net is 7% of the time; the rules engine is about 92% (listing/validating legal moves 44%, state copies and drops about 25%, the player's filtered view 10%).
- About 5 ms of CPU per net decision, nearly all engine. Plain self-play: about 21 games/s on this Mac with all threads, 39 games/s on the PC; about 85 net decisions per game.
- Search chunks split games statically over threads; the slowest thread has 18-44% more work than the mean.
- Phase 0: the drafter keeps its edge in pods full of its own copies (0.74 / 0.70 / 0.725 vs heuristic drafting with 1 / 4 / 7 copies);
  card-swap ablations (40 paired games per swap) have no measurable signal (split-half r = -0.007); search at 16 / 32 / 64 sims beats the net 0.525 / 0.580 / 0.580 (each +-0.05).

## Rules for this machine (important)
- The Mac (14 cores, 24 GB RAM, already swapping) is the user's work machine and is also running their `phase0` job. Do not touch phase0, trainctl's server
  (port 8765), or anything you did not start. Stop only your own processes, by PID. Never pkill/killall.
- CPU work over about a minute or over 2 threads goes through the shared queue, one job at a time:
    python3.12 mtg/tools/lab_queue.py --lane cpu --prio 50 --add NAME --env K=V ... -- CMD ARGS     ("{threads}", "{repo}", "{py}" are filled in)
  GPU (PyTorch "mps") work goes through --lane gpu the same way. Results: mtg/data.nosync/lab/queue/LANE/PRIO-NAME.{log,done}.
  Wait for a step with a background Bash command:  until [ -e .../PRIO-NAME.done ]; do sleep 5; done
  Keep single steps short (aim for under 15 minutes; split longer ones) so others get a turn. --list shows the queue.
- Keep each process under about 5 GB of memory. Load data chunk by chunk, not all at once, if it is big. In PyTorch on MPS cap the memory
  (torch.mps.set_per_process_memory_fraction) and call torch.mps.empty_cache() now and then.
- Scripts that run long must save their state and resume, and stop cleanly on Ctrl-C / SIGTERM without losing progress.
- Keep disk writes modest (a few GB in total at most). Never delete data you did not create.
- Use python3.12 (numpy, scipy, sklearn 1.5, torch 2.15 with MPS, pandas, matplotlib, safetensors). Install nothing.
- 17Lands (human) data is a yardstick only. It must never train an agent, a scorer or a reward.
- No git commits, pushes, branches or config changes. No messages or notifications to anyone. Leave the PC alone.
- Work only on files you create, unless your task says otherwise. Another agent or the main session may be editing selfplay/src and mtg/ai/src.

## What to hand back
- A report at the path your task names, under mtg/research/bridge2/. Plain, short sentences; lead with the answer; tables for numbers;
  every measured number with its uncertainty (95% interval) and sample size; say what you did NOT check.
- Before an experiment, write down which result would change the decision. After it, say what the result means for the next run.
- Your final message: at most 300 words, the findings with their numbers, and anything that looked wrong. Scripts worth keeping go in mtg/tools/ with a docstring.
