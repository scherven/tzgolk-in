# mtg: draft-and-play AIs on phase-rs

Design docs:

| File | What |
|---|---|
| [DESIGN.md](DESIGN.md) | phase survey, information rules, training plan |
| [DRAFT_ROOM.md](DRAFT_ROOM.md) | the event loop: packs, draft, build, Swiss, records |
| [REWARDS.md](REWARDS.md) | how a game result becomes a reward for every pick, build and play |
| [SET_COVERAGE.md](SET_COVERAGE.md) | which sets and cubes phase supports |
| [UNSUPPORTED_FIRST_SETS.md](UNSUPPORTED_FIRST_SETS.md) | unsupported cards in M10, KTK, ISD, ROE, RTR |

## Layout

```
mtg/
  phase.nosync/        phase-rs checkout (gitignored, outside iCloud sync)
  phase-wt.nosync/     worktrees where card fixes are developed (gitignored)
  phase-bots/          phase's draft bot + deck suggester, compiled natively
  room/                the draft room crate and the `room` CLI
  train/               Python: deck strength model, reward targets
  data -> data.nosync  draft-pools.json, cube lists, run outputs (gitignored)
  target.nosync/       cargo build output (gitignored)
```

## Setup (once)

```bash
cd mtg
git clone https://github.com/phase-rs/phase.git phase.nosync
(cd phase.nosync && ./scripts/gen-card-data.sh)        # card-data.json + coverage-data.json
mkdir -p data.nosync && ln -sfn data.nosync data
curl -L -o data/draft-pools.json https://data.phase-rs.dev/draft-pools.json
```

The toolchain is pinned to phase's nightly (`rust-toolchain.toml`).

**Card fixes:** our phase fixes live on `tzgolk/*` branches in `phase.nosync`. They are merged into the checkout the room builds against; `git -C phase.nosync log` shows which commit is in use. Every event record carries that commit.

## Commands

```bash
cargo build --release -p mtg-room
R=target.nosync/release/room

# What a format looks like after bans (unsupported cards are banned by default)
$R format --format set:M10
$R format --format cube:pauper:data/cubes/thepaupercube.txt

# Run events: 8 seats of phase's Medium bot, 100 rooms, 3 Swiss rounds, Bo1
$R run --format set:KTK --agents phase:Medium*8 --rooms 100 --out data/runs/ktk-audit.jsonl

# Mixed seats; best of 3
$R run --format set:ISD --agents random,phase:Easy*7 --best-of 3 --rooms 10 --out data/runs/mix.jsonl

# Audit: crashes, stuck games, timing, per-card draw counts and GIH win rates
$R audit data/runs/ktk-audit.jsonl --out data/runs/ktk-audit.json

# Exact replay of recorded games
$R replay data/runs/ktk-audit.jsonl --games 50
```

**Interrupting and resuming:** `run` appends and flushes one line per finished room. An interrupted run loses only the rooms in flight. Rerunning the same command skips rooms already in the file.

```bash
cd train
python3 deck_strength.py ../data/runs/*.jsonl --out ../data/deck_model.json
python3 targets.py ../data/runs/*.jsonl --model ../data/deck_model.json --out ../data/targets.jsonl
```

## Agents

| Spec | Draft | Build | Play | Information |
|---|---|---|---|---|
| `random` | uniform | random 2-colour | uniform over candidates | fair |
| `phase:<Difficulty>` | phase `bot_pick` | phase `suggest_deck` | phase AI | **privileged**: reads the full game state |
| `phase-fair:<Difficulty>` | same | same | phase AI with determinization on | samples from the opponent's real decklist |
| learned (next) | `PickObs` | `BuildObs` | `PlayObs` | fair by construction |

A learned agent implements `room::agent::Agent`. It only ever receives the observation structs in `room/src/obs.rs`. The game view in them comes from phase's `filter_state_for_viewer`, which hides other hands and every library and zeroes the RNG.

## Sets and cubes

- **A set** is any code in `data/draft-pools.json`: 179 sets with real collation.
- **A cube** is any list file with one card per line, optionally counted (`2 Island`), which is CubeCobra's export format.
- Unsupported cards, as judged by phase's coverage data, are banned by default. `--allow-unsupported` turns that off.
- `--ban-file` adds names, for example cards the audit catches misbehaving.

Everything downstream (records, rewards, the deck model) is defined over card names and deck lists, so nothing is set-specific.
