# mtg: draft-and-play AIs on phase-rs and Antikythera

Design docs:

| File | What |
|---|---|
| [ENGINE_SWITCH.md](ENGINE_SWITCH.md) | why and how the play net moved to a second rules engine, Antikythera |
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
  antikythera.nosync/  Antikythera checkout, branch tzgolk/base (gitignored)
  aky/                 the play layer on Antikythera: the program aky-play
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

**Antikythera** (`antikythera.nosync`; our programs are built from the folder that `Cargo.toml` names, now the working copy `antikythera-layer.nosync`) is a second rules engine. Without our player on top it plays random games about 100 times as fast as phase on the Mac. Without its checkout cargo builds nothing in this folder, phase's programs included. A computer paired with another one gets it, with our commits, from `python3.12 ../selfplay/tools/trainctl.py sync-code OTHER`. From the internet (upstream only, without our branch):

```bash
git clone -c core.autocrlf=false -c core.longpaths=true --depth 1 https://github.com/Epistemic-Technology/Antikythera.git antikythera.nosync
```

Its cards are compiled into the program from the files in the checkout, so the line endings must stay as they are, and a card fix needs a new build.

## Two programs that play

| Program | Engine | Use |
|---|---|---|
| `aky-play` | Antikythera | training the play net, matches among our own nets and the floor |
| `mtg-play` | phase | matches against phase's AI (`bot:phase`) and the old net, second opinion on the rules |

Both have the same commands, inputs and actions, so a net plays in either. Runs, logs and win rates don't mix: a run keeps its program and its build, a game log replays only on the program that wrote it, and results name theirs. Rooms, puzzles, drafts, builds and the viewer are phase's. `python3.12 tools/engine_tools_test.py` tests that the tools keep them apart.

**Card fixes:** our phase fixes live on `tzgolk/*` branches in `phase.nosync`. They are merged into the checkout the room builds against; `git -C phase.nosync log` shows which commit is in use. Every event record carries that commit.

## Commands

```bash
cargo build --release -p mtg-room      # everything, as on the other computer: cargo build --release --workspace
R=target.nosync/release/room

# What a format looks like after bans (unsupported cards are banned by default)
$R format --format set:M10
$R format --format cube:pauper:data/cubes/thepaupercube.txt

# Run events: 8 seats of our heuristic bot, 100 rooms, 3 Swiss rounds, Bo1
$R run --format set:KTK --agents heuristic*8 --rooms 100 --out data/runs/ktk-audit.jsonl

# Mixed seats; best of 3
$R run --format set:ISD --agents random,heuristic*7 --best-of 3 --rooms 10 --out data/runs/mix.jsonl

# Audit: crashes, stuck games, refusals, timing, per-card draw counts and GIH win rates
$R audit data/runs/ktk-audit.jsonl --out data/runs/ktk-audit.json

# Traced run for the viewer (boards + per-play weights; ~100x larger records)
$R run --format set:M10 --agents heuristic*8 --rooms 1 --trace --out data/runs/m10-trace.jsonl

# Exact replay of recorded games
$R replay data/runs/ktk-audit.jsonl --games 50

# Engine refusals (see below), from room files or a training run's notes
$R refusals data/runs/ktk-audit.jsonl
$R refusals data.nosync/runs/play-m10/notes/

# Replay one game to its first refusal and try every candidate there
$R probe data/runs/ktk-audit.jsonl --seed GAME_SEED
```

Net agents (`net:play=…`) need the `mtg` binary from `ai/` (`target.nosync/release/mtg run --format … --agents net:play=PATH,heuristic*7 …`); it takes the same commands.

### Refusals

phase sometimes offers a move it then rejects (its candidate generator and its rules disagree), or a cast that can't be completed. Neither ends the game:

- **Refused move:** the room and the training layer strike it, and the seat decides again. In training, the struck decision's sample is dropped.
- **Cast that can't be completed** (only Cancel left, or nothing offered at all): it is cancelled and not offered again at that point. This stops cast-then-cancel loops.

Each case is recorded with its decision kind, card, action and the engine's own error message:

- **Room files:** in each game's `refusals`, and summarised by `audit`.
- **Training:** in `RUN/notes/iNNNNN.jsonl`.

After a run, `room refusals` ranks the cases by count, and `room probe` reproduces one, ready to fix in phase.

**Interrupting and resuming:** `run` appends and flushes one line per finished room. An interrupted run loses only the rooms in flight. Rerunning the same command skips rooms already in the file.

```bash
cd train
python3 deck_strength.py ../data/runs/*.jsonl --out ../data/deck_model.json
python3 targets.py ../data/runs/*.jsonl --model ../data/deck_model.json --out ../data/targets.jsonl
```

## Rewards

The reward definitions are in `train/rewards.toml`. You choose there:

- the play outcome values;
- how aborted games are treated;
- the game or match unit;
- the deck strength field;
- the build and pick terms and their weights;
- the pick shaping.

The terms themselves are named functions in `train/rewards.py`. To add one, write a function and register it, then name it in the config.

`targets.py --config other.toml` makes targets under another definition. Every row carries the config's hash, and one output file never mixes two configs.

## Viewer

`viewer/index.html` is one static page with no build step.

**Opening it:** drop an events file on it, plus `targets.jsonl` and `deck_model.json` if you want rewards shown. Or serve `mtg/` and pass the files in the URL:

```bash
python3 -m http.server 8765 --bind 127.0.0.1    # from mtg/
# http://127.0.0.1:8765/viewer/?events=../data/runs/x.jsonl&targets=../data/targets.jsonl&model=../data/deck_model.json
```

**Tabs:**
- **Draft:** every pack as the seat saw it, with the agent's weight per card. Also the cards taken since the seat last saw that pack, the pick's shaping reward and return, and the pool so far.
- **Build:** pool cards split into main deck and sideboard, with the builder's weight per card. Also the agent's note on how it built, and S(D), S*(P) and the build reward.
- **Games:** every decision, with the board at that moment, the options with the agent's weight on each, and the one chosen. This needs a run made with `room run --trace`.
- **Event:** standings, deck strengths, pick and build rewards per seat.

Hovering a card name shows its image from Scryfall, in the printing from the room's set (falling back to the default printing for cards the set never printed, and for cubes); only the card name and set code are sent. There's a checkbox to turn this off.

## Agents

| Spec | Draft | Build | Play | Information |
|---|---|---|---|---|
| `random` | uniform | random 2-colour | uniform over candidates | fair |
| `heuristic` | card value + colour commitment | best colour pair | scores each candidate (`room/src/heuristic.rs`) | fair |
| `net:pick=P,build=P,play=P[,temp=T]` | pick net | build net | play net (heuristic for any net not given) | fair by construction |

A learned agent implements `room::agent::Agent`. It only ever receives the observation structs in `room/src/obs.rs`. The game view in them comes from phase's `filter_state_for_viewer`, which hides other hands and every library and zeroes the RNG.

## Sets and cubes

- **A set** is any code in `data/draft-pools.json`: 179 sets with real collation.
- **A cube** is any list file with one card per line, optionally counted (`2 Island`), which is CubeCobra's export format.
- Unsupported cards, as judged by phase's coverage data, are banned by default. `--allow-unsupported` turns that off.
- `--ban-file` adds names, for example cards the audit catches misbehaving.

Everything downstream (records, rewards, the deck model) is defined over card names and deck lists, so nothing is set-specific.
