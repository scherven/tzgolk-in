# selfplay: the game-agnostic training layer

```
selfplay/   (this)       Game trait, net inference, batched runner, records,
                         collect / arena / search, PPO trainer, tools
<game>/ai/  (a layer)    implements selfplay::Game for one engine:
                         action ids, encoder, dealer, scripted bots
<game>/     (an engine)  rules only
```

A game layer implements [`Game`](src/game.rs) and exposes the commands with a one-line
binary: `fn main() { selfplay::cli::main::<MyGame>() }`. Nothing in `selfplay` knows any
game's rules. The Python trainer reads only the spec (`<bin> spec`). Layers so far:
`brass/ai` and `toy/`, a template game that also proves nothing Brass-specific has
leaked in. See **[NEW_GAME.md](NEW_GAME.md)** for adding a game, and for how Tzolk'in and
Wingspan would fit.

- **Rust (`src/`)**
  - `game.rs` defines the contract.
  - `nn.rs` does inference (Accelerate sgemm) through `Net::evaluate`: games and legal
    ids in, legal-action logits and values out. It includes the optional sparse ids and
    action features (see NEW_GAME.md).
  - `runner.rs` plays many games per thread with batched net calls.
  - `records.rs` holds the formats: temporary training shards, and kept game logs of
    about 2 bytes per decision that replay exactly.
  - `cli.rs` has `spec`, `collect`, `arena` (paired deals with a 95% CI; `--results FILE`
    keeps every game's result) and `replay-check`.
  - `bank.rs` plays out the options of sampled decisions in shared worlds, to measure what
    search could gain at any budget (`<bin> bank`).
  - `search.rs` is Gumbel root search.
  - `chance.rs` has the deal-seeded shuffles and dice that make replay and paired deals
    work.
- **Python (`train/`)**
  - `model.py` defines the net and the export.
  - `shards.py` reads the training shards.
  - `ppo.py` is the trainer: resumable, Ctrl-C safe, with a `--stop-at` deadline.
- **Tools (`tools/`)**
  - `service.py` runs jobs under launchd: start / stop / status / remove.
  - `watch.py` shows a live progress view of one or more runs.
  - `campaign.py` runs several PPO runs side by side until a deadline, from a JSON
    file.

Policy specs for the arena:
- `net:PATH`, the argmax policy;
- `net:PATH@T`, sampling at temperature T;
- `net:PATH^M`, the net asked in the game's mode M (`Game::set_mode`) instead of the one
  its file names;
- `search:PATH@SIMS[,K]` or `search:PATH@key=v,...`, Gumbel root search (keys in
  `SearchCfg`; e.g. `ahead=4` stops a playout 4 game phases later and lets the value head
  judge);
- `bot:NAME`, a scripted bot from the layer;
- `random`.

Python needs torch, numpy and safetensors (`train/requirements.txt`). It is found via
`$SELFPLAY_PYTHON`, `selfplay/train/.venv` or `rs/train/.venv`.

**launchd and ~/Documents:** macOS blocks launchd-started `bash` from reading ~/Documents.
Start jobs with `/usr/local/bin/python3.12 script.py`, as `tools/campaign.py` expects.
