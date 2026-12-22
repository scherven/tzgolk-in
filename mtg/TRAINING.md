# Training the draft, build and play nets

Three nets per format, trained with the repo's selfplay framework (`selfplay/`, PPO in `selfplay/train/ppo.py`):

| Layer | Binary | Episode | Score |
|---|---|---|---|
| draft | `mtg-draft` | one pod draft, every seat a player | S*(pool) from the deck model, per seat |
| build | `mtg-build` | one pool (from event records) built card by card, then basics | S(D) − S*(P) |
| play | `aky-play` (Antikythera) or `mtg-play` (phase) | one game between two decks (from event records) | +1 / −1, draw 0 |

The two play programs have the same inputs, actions and commands; [ENGINE_SWITCH.md](ENGINE_SWITCH.md) says where they differ. A net goes from one to the other, a run doesn't.

Each layer implements selfplay's `Game` trait in `ai/src/{draft,build,play}.rs`. The encoders are the same code the room's `net:` agent uses (`ai/src/net_agent.rs`), so a net sees the same inputs in training and in the room.

**Information rules:**
- Pick inputs come from `PickObs`: the pack, your pool, and the packs you've seen.
- Build inputs are your pool and the deck so far.
- Play inputs come from phase's `filter_state_for_viewer` for the deciding seat, plus your own decklist and what the opponent has shown this match.
- The critic alone also sees the opponent's hand (`encode_hidden*`). It is used only for training targets, never by the policy.

## Inputs, briefly

- **Cards:** each format has a vocabulary: its card list plus the basics, with index 0 for tokens and unknown cards.
  - Zone contents are sparse ids, vocabulary × slot. Examples: my hand, my untapped battlefield, opponent graveyard, my library deduced from my decklist.
  - Every card also has 40 format-free feature bytes from its rules: mana value, pips, types, P/T, evergreen keywords, ability counts. A later net for any cube can lean on these.
- **Pick and build actions:** the action id is the card's vocabulary id. The id head learns a value for each card, and the action features add card features, copies already owned, colour fit and rarity.
- **Play actions:**
  - An action about one card (play a land, cast, activate, target, attack with, block with, select) gets an id for that card and that kind of action.
  - Anything else gets a positional id: 0 is pass, then list order.
  - The action features describe the action generically. They also include the heuristic agent's score for it, an inductive bias the net is free to ignore.

## Environment

The binaries read their format and data from the environment (`ai/src/ctx.rs`):

```bash
export MTG_FORMAT=set:M10                       # or cube:pauper:data/cubes/thepaupercube.txt
export MTG_EVENTS=data/runs/m10-base.jsonl      # decks (play) and pools (build) come from here
export MTG_DECK_MODEL=data/deck_model.json      # draft/build scores; heuristic card values without it
```

## Order

1. **Baseline events with the heuristic agent.** These give decks, pools and the first deck model.
   ```bash
   cargo build --release -p mtg-ai
   B=target.nosync/release
   $B/mtg run --format set:M10 --agents heuristic*8 --rooms 2000 --out data/runs/m10-base.jsonl
   (cd train && python3 deck_strength.py ../data/runs/m10-base.jsonl --out ../data/deck_model.json)
   ```
2. **Play net.** Self-play on the banked decks. Evaluation is against the heuristic bot by default (`spec.eval_opponent`).
   ```bash
   python3 ../selfplay/train/ppo.py --bin $B/mtg-play --run data/train/m10-play --players 2 --games 400
   ```
3. **Refit the deck model** on games played by the play net (`mtg run --agents net:play=...*8`).
4. **Build net:** `ppo.py --bin $B/mtg-build --players 1 ...`.
5. **Draft net:** `ppo.py --bin $B/mtg-draft --players 8 --residual ...`.
   - The game's baseline is Φ(P), the strength of the partial pool, so the residual value head learns the potential-shaped return of REWARDS.md §5.
6. **Evaluate in the room:** `mtg run --agents net:pick=..,build=..,play=..*4,heuristic*4` with the viewer.

## Refusals

The play layer strikes a move phase refuses (the seat decides again, and the sample is dropped), and cancels a cast it can't complete. Every case goes to `RUN/notes/iNNNNN.jsonl`. At the end of a run:

```bash
target.nosync/release/room refusals RUN/notes/
```

This lists the cases by decision kind and card, with an example action and the engine's error. Fix the frequent ones in phase, with a regression test, then retrain.

## Known differences from REWARDS.md

- `ppo.py` rewards a seat's score minus the mean of the other seats. For the draft, that makes the reward relative to the pod's pools, not absolute S*(P), so hate-drafting counts.
- The pick shaping comes from the residual baseline, not from `rewards.toml`. The Python targets (`train/targets.py`) still follow the config, for supervised or offline training.
- Search (`selfplay` `--search`) is not supported for the MTG layers: `determinize` does not resample hidden cards.

## Human data (17Lands)

17Lands publishes Arena draft, game and per-turn replay data per set under CC BY 4.0 (https://www.17lands.com/public_datasets; credit 17Lands when sharing results). `tools/fetch-17lands.sh FDN DSK KTK KHM` downloads it into `data.nosync/17lands/`. It fetches one file at a time from their file host, never their API, and rerunning it resumes. Sets with data: FDN, DSK, KTK (draft, game, replay); KHM (game only). M10, ISD, ROE and RTR have none.

**Pick pretraining** (behaviour cloning on human picks):

    gzip -dc data.nosync/17lands/draft_data_public.FDN.PremierDraft.csv.gz |
      MTG_FORMAT=set:FDN target.nosync/release/mtg-17l picks --cards data.nosync/17lands/cards.csv \
        --set FDN --holdout-from 2024-12-06 --holdout-every 20 --out data.nosync/human/fdn-premier
    python3.12 train/pick_baseline.py --data data.nosync/human/fdn-premier
    python3.12 train/pretrain.py --data data.nosync/human/fdn-premier --run data.nosync/pretrain/fdn-pick --device cpu

- **The split:** a draft is held out if it started on or after `--holdout-from`, or if its id hashes into a 1-in-`--holdout-every` slice. Held-out drafts are never trained on; they are the comparison data.
- **Encoding:** picks use the room's own `PickView`, so the net (`RUN/net.safetensors`) drafts in the room as `net:pick=…`, and `RUN/state.pt` works as `ppo.py --init`.
- **Vocabulary:** includes banned (not yet supported) cards, so card ids don't shift as cards get fixed.

FDN Premier Draft (2026-12-16), share of held-out picks matching the human's:

| Model | All | Top drafters | Picks 2-5 | Picks 6-9 |
|---|---|---|---|---|
| Pick-rate ranking | 44.3% | 46.0% | 39.7% | 36.9% |
| Pretrained net (2 epochs) | 68.3% | 69.6% | 64.4% | 64.9% |

## Card table (format-free card descriptions)

- **Card vectors:** every layer's ids name cards, and each card is also described by a vector built from phase's parsed card (`room/src/rules_tokens.rs`).
  - It holds: types, keywords, every ability's context, effect chains, targets, costs, numbers, and both faces.
  - `mtg-cards show "Card Name"` prints a card's tokens.
- **Format row:** the table's last row describes the format: the mean vector of its cards.
- **How the net reads it** (selfplay `Entities`; `model.py`): an encoder over the table feeds the trunk (per sparse slot and through the format row) and the action head. Free per-card vectors remain by default.
- **`--no-ids`** (ppo.py, pretrain.py): cards are read only through the table. That is the cross-set and old-set mode.
- **Absorbing phase changes:** the token list (`room/rules-tokens.txt`) is append-only. `tools/sync-phase.sh` appends tokens introduced by phase updates, and unlisted tokens hash into reserved slots. Nets trained on a shorter table load with zero weights for the new columns.

## Human data for every layer (FDN)

    MTG_FORMAT=set:FDN target.nosync/iter/mtg-17l cards > data.nosync/human/fdn-cards.json
    python3.12 train/human_deck_strength.py --games data.nosync/17lands/game_data_public.FDN.PremierDraft.csv.gz \
        --cards data.nosync/human/fdn-cards.json --out data.nosync/human/fdn-deck-model.json
    python3.12 train/human_decks.py --set FDN --data data.nosync/17lands --out data.nosync/human/fdn
    export MTG_DECK_MODEL=$PWD/data.nosync/human/fdn-deck-model.json \
           MTG_HUMAN_DECKS=$PWD/data.nosync/human/fdn-decks.jsonl MTG_HUMAN_POOLS=$PWD/data.nosync/human/fdn-pools.jsonl

- **Deck model** (the draft and build reward). Fitted on 645k human games; play/draw and drafter skill are controls.
  - Per-card weights, plus a term for the number of colours.
  - The greedy "best deck from this pool" tries each colour pair.
  - Held-out AUC: 0.597, against 0.581 for the controls alone.
- **Decks:** 137k human decks give the play layer real decks. Decks containing unsupported cards are skipped.
- **Pools:** 107k final pools give the build layer real pools. Unsupported cards are dropped from them.
- **Held-out drafts** are excluded from all of the above.

Builds: `cargo build --release` for everything since 2026-12-22 (no LTO: about 6 minutes from nothing on the Mac, 3 after an engine change, 10 seconds after one of ours). `--profile iter` is the same in its own folder; `--profile lto` is the old release build, about 2.5% faster in play but 40 minutes. Never compare speeds across two profiles.

## Several computers (and Windows)

- **Platforms:** training runs on macOS, Linux and Windows. Off macOS, the net runs on a built-in matrix kernel instead of Apple's Accelerate; outputs match to within 2e-6, at the same speed.
- **How fast a computer is:**
  - Training device: each computer's `~/.trainctl.json` `"device"` (this Mac: `mps`). The Mac's GPU needs torch 2.15 or later; torch 2.5 crashes in an MPS index kernel. On FDN, 1000 games, MPS roughly halves the update against CPU (draft ~9 s vs ~17 s) with Rust/PyTorch parity under 1e-6. `bench.py --real` defaults to cuda, else mps, else cpu.
  - `python mtg/tools/bench.py` measures game collection per layer and the update speed on every torch device the computer has. It then estimates iterations per hour.
  - Results go to `data.nosync/bench/<host>.json`.
  - `bench.py --compare` prints a table of all results.
  - `mtg/tools/ab.py --variant A [KEY=VALUE ...] --variant B ...` compares training variants (environment settings, another checkout's `ppo.py` with `PY=DIR`, other binaries with `BIN=DIR`) on real iterations, alternating A B A B, and checks that the first iteration's losses match (a speed-only change must not change them). `--profile-phases` (`PPO_PROFILE=1` in ppo.py) splits each update into load, old_logp, gae, train, save and stats.
  - `bench.py --real` (the one to trust) plays real ppo.py iterations per layer at the training shape: 2 iterations of 1000 games, each update timed on 20 minibatches and scaled up (checked against whole updates: 89.1 s against 89.7 s). It takes about 3.5 minutes and writes `<host>-real.json`. `--full` is the old slow way; `--layers` runs some layers and keeps the others' results; `--profile iter` skips the release build (about 10% slower than release on the build layer).
- **Moving a run** (`selfplay/tools/trainctl.py`, standard library only):
  - Each computer runs `trainctl.py serve`, which also serves a dashboard: runs, charts coloured by the computer that trained each stretch, and Stop, Start and Switch buttons.
  - `trainctl.py switch RUN OTHER` (or the Switch button) stops the run after its current iteration (`--now` interrupts it) and copies the changed files over the network.
  - The other computer then resumes the run with its own build, thread count and device. The build must be from the code in its checkouts. If its sources differ from those of the run's last program, that is written into `ppo.log` and `config.json`.
  - A stopped run keeps its build when it starts again. `trainctl.py start RUN --rebuilt` takes the newest one.
  - Non-owners mirror runs every 5 minutes, so a switch copies little.
  - Both computers must be on the same commits, with no uncommitted edits in engine code or the Python tools; `trainctl.py sync-code PEER` fetches them over the network as git bundles, with nothing pushed anywhere.
- **Dashboard:**
  - Plain tables of computers and runs, plus a chart for every number a run logs; a dashed line marks where a run changed computers.
  - The watch tab plays a room with a run's newest net (`mtg run --trace`, about 3 s) and opens it in `viewer/`. It also lists earlier rooms and the room files in the runs folder.
- **Shared training** (`trainctl.py helpers RUN pc`, or the helpers checkboxes on the dashboard): other computers play part of each iteration's games while the owner does the update (`selfplay/train/shared_collect.py`).
  - Each iteration the owner splits the games by each computer's measured speed, sends a helper the collect options (paths inside the run only) and merges the shards and game logs it returns.
  - The helper uses its own build. It must be from the same sources as the run's program (`mtg-play built` prints them) and report the same spec.
  - The log records `games_on_<computer>` per iteration.
  - A helper that fails or is late has its games played by the owner instead; one that failed is skipped for 5 minutes.
  - Not used by search runs, or when an option names a file outside the run.
- **`trainctl.py sync-data PEER`** copies generated card data and the human data over the network. It is resumable; `--all` adds the 17Lands downloads.
- **Setup on a new computer:** step by step for the Windows PC, written for Claude there, in `WINDOWS_SETUP.md`. In short:
  1. Clone tzgolk-in and phase, then run `trainctl.py init --name NAME --token TOKEN` using the token from the first computer's `~/.trainctl.json`.
  2. Run `trainctl.py pair` on both computers, then `sync-code`.
  3. Run the build command that `sync-code` prints.
  4. Copy or regenerate the card data, then run `bench.py`.
