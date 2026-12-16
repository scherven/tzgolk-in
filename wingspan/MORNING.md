# Good morning — what happened overnight (2026-12-01)

## Check the training run

```bash
cd ~/Documents/GitHub/tzgolk-in/wingspan
python3 tools/progress.py            # progress bar, points and win rate per generation
python3 tools/progress.py --watch 30 # live view
```

- **Run `all4`:** 4 players, every card set (core, European, Oceania, Asia,
  Americas and all 6 promo packs), 200 simulations per move.
- **Bootstrap:** generation 1 first plays 4,000 games with rollout MCTS.
  Every generation after that plays 3,000 games, trains, then gates the new
  net in an arena against the current best and a fixed rollout anchor.
- **Measuring progress:** "average points per game vs the rollout anchor" and
  win share against it (an equal player wins 0.25).
- **Keeping it alive:** `tools/watchdog.sh` restarts the supervisor whenever it
  dies, and every stage resumes from disk.
- **Sleep:** `caffeinate` stops the Mac idle-sleeping while the watchdog runs.
  Closing the lid still sleeps it.
- **Stopping it:**
  - `touch data/runs/all4/STOP` stops it between generations.
  - `touch data/runs/all4/NO-WATCHDOG` stops the watchdog.
  - Both are needed to stop for good.
- **Disk:** about 15 GB was free at launch. The supervisor prunes old replay
  data and pauses itself below 4 GB.

## Watch or play a game

```bash
cargo run --release --bin gui -- --open   # http://127.0.0.1:8790
```

## What was built (branch `wingspan-engine`, local commits only, nothing pushed)

- **Rules engine:** core plus European, Oceania, Asia (birds and rules only;
  no Flock or Duet), Americas (with the hummingbird garden) and the 6 promo
  packs. 707 birds and 40 hummingbirds are encoded. Each set is a game option.
- **Docs:** one rules spec per set, every rule cited: `RULES-CORE.md`,
  `RULES-EUROPEAN.md`, `RULES-OCEANIA.md`, `RULES-ASIA.md`,
  `RULES-AMERICAS.md`, `RULES-PROMOS.md`.
- **Reviews:** every set had one or more independent agent reviews. All
  WRONG findings were fixed, and fixed birds were re-reviewed. Live counts are
  in `STATUS.md`.
- **Training pipeline:** `TRAINING.md` describes it: a hidden-information
  encoder, MCTS with chance nodes and determinization, self-play, PyTorch
  training with Rust/PyTorch parity checks, an arena and a resumable
  supervisor. It was checked with 13,200 self-play games across every set and
  zero panics.

## Needs you (in `DECISIONS-PENDING.md`)

Every ambiguous rule I settled while you slept is logged there with sources.
These ones need a physical-component check:

- **Q2:** the bonus card points for Photographer, Backyard Birder and
  Anatomist (still provisional).
- **O1:** the Oceania die faces (three faces assumed).
- **O5:** the Oceania mat values (read from the rulebook image).
- **M3:** the hummingbird track sides. Only 2 of the 10 are printed in the
  rulebook.
- **P5:** the opposite faces of a die (Black-and-White Warbler).
- **M2:** the seven Americas "X" costs, read as "one of".
- **A2:** whether White-Browed Tit-Warbler counts for Anatomist.

If any of these changes, the engine changes too, and the training run should
be restarted with a new run name.
