# Wingspan training

AlphaZero-style self-play for the Wingspan engine: Rust self-play and search,
PyTorch training, a gated generation ladder, and an unattended supervisor.
Modelled on the Tzolk'in pipeline in `rs/` (which this does not touch).

```
src/encode.rs   observation encoder (what one seat sees)
src/nn.rs       Rust inference from safetensors
src/mcts.rs     IS-MCTS with chance nodes, max^n values
src/agent.rs    agent specs: random, policy:NET, mcts:SIMS:{rollout,uniform,NET}
src/record.rs   fixed-size shard records, repair, Ctrl-C handling
src/bin/{selfplay,arena,netcheck}.rs
train/          replay.py model.py train.py export.py parity.py
tools/ladder.py         one generation per `step`
tools/train_forever.py  generation after generation, unattended
data -> data.nosync/    all run data (gitignored, outside iCloud sync)
```

## 0. Launching the long run

Exact commands (from `wingspan/`; core, 4 players):

```bash
python3 tools/ladder.py init --run core4          # once: config + pinned binaries
nohup python3 tools/train_forever.py --run core4 > data/runs/core4.out 2>&1 &
```

With expansion sets (`Config.sets` is a bitmask by `data::Set`; names: `core
european oceania asia americas promo-us promo-ca promo-uk promo-nz
promo-europe promo-asia`, joined with `+`, or `all` = every implemented set).
A set is accepted only once the engine encodes its powers (`agent::
set_implemented`; on 2026-12-01: every set, the six promo packs included; `promos` is not a
`--sets` name for the ladder, list the packs); `init`
checks the value with the pinned `selfplay --check-sets` and refuses anything
else:

```bash
python3 tools/ladder.py init --run all4 --sets core+european+oceania+asia
nohup python3 tools/train_forever.py --run all4 > data/runs/all4.out 2>&1 &
```

A run's configuration is fixed at `init` (`data/runs/NAME/config.json`);
change it later with `ladder.py config --run NAME --set key=value` (takes
effect at the next stage that reads it; do not change `sets` or `players` of
a running campaign, start a new run). Defaults (`ladder.py` `DEFAULTS`):
4 players, 200 simulations (fast searches 50, half the moves), 6,000
bootstrap games then 3,000 games per generation, 3,000 training steps of 512,
a 1 M-record window, a 256-wide 4-block net (lr 3e-4, wd 1e-2, 50% card-row
dropout, value weight 0.5, early stopping on held-out loss after 25% of the
steps), `mix` 0.5, 50-block gating arena (accept at
win share ≥ 1/players + `gate_margin`, default 0) + 25-block rollout anchor.
`gate_margin=-1` turns gating off (AlphaZero-style: every generation becomes
the self-play agent).

**Before launching, check the disk (`df -h ~`).** On 2026-11-30 the volume
had only 13-18 GB free (of 1.8 TB). A record is 3.3 KB (3,312 bytes with
encoder v3; v1 was 2.4 KB) and a game writes ~200-220 of them (~700 KB/game; core+european+
oceania measured 219 per bootstrap game), so a 3,000-game generation is
~2.1 GB, the 6,000 bootstrap games ~4.3 GB and the 1 M-record window
~3.3 GB. The supervisor
deletes replay directories that have fallen out of the window (keeping one
extra) and pauses below 4 GB free (`--min-free-gb`); steady state is about
window + 2 generations ≈ 7-8 GB plus ~55 MB of nets per generation. If space
is tighter, lower `window` and `games`; if there is more, raise both (more
games per window is what the value head needs most, §6).

**Engine or encoder changes during a run.** Binaries are pinned per run in
`data/runs/NAME/bin/` at `init`, so editing the engine does not change a
running campaign. To pick up changes: `ladder.py rebuild --run NAME`. If the
encoder layout changed (`encode::ENCODER_VERSION`, or any feature added), old
replays and nets are incompatible (both are refused loudly, never misread):
start a new run instead.

## 1. Start, monitor, stop, resume

| what | how |
|---|---|
| start / resume | `python3 tools/train_forever.py --run NAME` (same command both times) |
| one generation by hand | `python3 tools/ladder.py step --run NAME` |
| status (machine-readable) | `python3 tools/train_forever.py --run NAME --status` or `data/runs/NAME/status.json` |
| history | `python3 tools/ladder.py report --run NAME`, `data/runs/NAME/ledger.jsonl` |
| live output | `data/runs/NAME/work/genNNNN/ladder.log`, `data/runs/NAME/supervisor.log` |
| self-play progress | `data/runs/NAME/replay/gNNNN/progress.json` |
| loss curves | `data/runs/NAME/work/genNNNN/loss.jsonl` |
| stop gracefully | Ctrl-C once, `kill -INT <pid>` / `kill -TERM <pid>`, or `touch data/runs/NAME/STOP` (between generations) |
| stop now | Ctrl-C twice (finished games and checkpoints are still kept) |
| limits | `--max-gens N`, `--max-hours H`, `--patience K` (stop after K rejected gens in a row) |

**Durability.** Nothing lives only in memory:

- Self-play writes each finished game to its thread's shard in one write and
  `fsync`s it before counting it. A crash can leave only a torn tail, which
  the next start cuts off (`record::repair`). `--games` is a total, so the
  same command resumes. One Ctrl-C finishes the games in flight and exits 130.
- Training checkpoints model + optimizer + step + RNG atomically every 200
  steps and on Ctrl-C/SIGTERM, and resumes from it. `final.pt` is written last.
- Export writes to a temp name and renames; the Rust/PyTorch parity check must
  pass before the net is used.
- The arena appends each game to a jsonl file as it finishes and skips those
  on restart.
- A generation is committed by one appended line in `ledger.jsonl`, after the
  net is copied into `nets/`. A generation without a ledger line is redone
  from whatever stages are already on disk.
- The supervisor retries a failed step with backoff (30 s doubling to 30 min).
- **A game that panics** (an engine bug) does not take a stage down. Each
  self-play game is a function of its own seed: the game is logged to
  `replay/gNNNN/failed/SEED.txt` (seed, replay command, message, state),
  skipped and replaced; self-play gives up (exit 1) only past max(20, 5%) of
  the games. Reproduce one with `selfplay --replay SEEDHEX` plus the run's
  `--agent/--players/--sets` flags. The arena logs a panicking game to
  `OUT.failed.jsonl` and skips it; its block never completes, and the gate
  tolerates up to 10% such blocks (`blocks_failed`).
- `cargo run --release --bin fuzz -- --sets all --det 10` also determinizes
  every 10th decision for every seat and plays each determinization to the
  end, checking invariants and legal steps (what IS-MCTS does per simulation).

## 1a. Plan flags (run config keys)

Every IMPROVEMENT-PLAN.md change the ladder can run is a run-config key whose
default is the old behaviour; a run that sets none of them issues exactly the
old commands (the `train.py` command line is byte-identical: a flag is passed
only when its key differs from the default). Set them at `init` or later:

```bash
python3 tools/ladder.py init --run f4test --set warm_from=best --set gate=sprt
python3 tools/ladder.py config --run f4test --set reservoir=data/runs/x/replay/g0000 --set reservoir_share=0.3:0.1
```

List values are comma-separated. `WINGSPAN_RUNS=DIR` puts runs under DIR
instead of `data/runs` (tests; `progress.py` and `snapshot.py` honour it too).

| key | default | plan | effect |
|---|---|---|---|
| `drop_mode` | `plain` | F1 | `train.py --drop-mode plain\|rescale\|random` |
| `value_per_game` | `0` | V1(a) | `--value-per-game 1`: value/score loss weighted 1/records per game |
| `value_positions` | `0` (all) | V1(a) | `--value-positions K`: K records per game carry value/score loss |
| `early_floor` | `0.25` | — | `--early-floor F`: early stopping looks at checkpoints from F·steps |
| `early_metric` | `total` | — | `--early-metric total\|per-head` |
| `val_games` | `0` | V1/F3 | `--val-games N`: early-stopping split = N held-out games (0: 2,048 records, uid%20==0) |
| `test_dir` | `""` | — | `--test-dir DIR`: held-out test split, never used for selection → `work/genN/test.json` |
| `window_games` | `0` | F3 | `--window-games N`: window in games (0: `window` records) |
| `reservoir` | `[]` | F3 | `--reservoir DIR` per entry (e.g. the bootstrap replay) |
| `reservoir_share` | `""` | F3 | `"A:B"` (or `"X"`): batch share from the reservoir, linear from A at gen 1 to B at gen 1+`reservoir_decay_gens`; the ladder passes the number for this generation as `--reservoir-share X` (only with `reservoir` set) |
| `reservoir_decay_gens` | `10` | F3 | see above |
| `steps_per_record` | `0` | — | `--steps-per-record R`: steps = ceil(R · new records / batch) (0: fixed `steps`) |
| `warm_from` | `newest` | F4 | `newest`: previous generation's net, accepted or not (old rule). `best`: `nets/<best>.pt`, fresh while the best is the rollout agent |
| `gate` | `fixed` | F4 | `fixed`: `arena_blocks` blocks, accept at win share ≥ 1/players + `gate_margin`. `sprt`: see below |
| `sprt_p0`, `sprt_p1` | `0.25`, `0.29` | F4 | SPRT H0 / H1 win share vs the best |
| `sprt_max_blocks` | `400` | F4 | cap; at the cap accept iff mean block win share > p0 |
| `sprt_chunk` | `25` | F4 | arena blocks per SPRT look |
| `panel` | `0` | §2 | `1`: after the arenas, `tools/panel.py --pt work/genN/final.pt --net work/genN/genN.safetensors --test-dir <panel_test_dir> --out work/genN/panel.json [--prev-net nets/gen(N-1).safetensors] [--blocks panel_blocks] --threads T`; skipped if `panel.json` exists; its JSON goes into the ledger row as `panel` |
| `panel_test_dir` | `""` | §2 | required with `panel=1` |
| `panel_blocks` | `0` | §2 | `--blocks` for panel.py (0: its default) |
| `panel_cmd` | `""` | — | tests only: a script run instead of `tools/panel.py` |
| `keep_replay` | `0` | F3 | `1`: `train_forever` never prunes replay dirs |

**Self-play keys.** These change the `selfplay` commands. They are off by
default and stay out of `config.json` and the ledger's `config` unless set,
so a run that sets none of them has the old config, commands and ledger
byte for byte. A flag is passed only when its key is set. When any is set,
`work/genN/selfplay_cmd.json` and the ledger row (`selfplay`,
`value_only_games`) record the resolved commands.

| key | default | plan | effect |
|---|---|---|---|
| `value_only_games` | `0` | V1(b) | N > 0: after the main games, N more games by the same agent into `replay/gNNNNv` with `selfplay --full-prob 0 --fast-sims <value_only_sims> --value-only <value_only_k> --seed 500000+k`. Training reads each `gNNNNv` right after its `gNNNN`. Their records have zero visits, so `train.py` leaves them out of the policy loss and uses them for value/score only (no flag needed). |
| `value_only_k` | `8` | V1(b) | `--value-only K`: value-only records written per game |
| `value_only_sims` | `16` | V1(b) | `--fast-sims` for the value-only games |
| `opponent` | `""` | Tier 3 | `--opponent SPEC --opponent-prob <opponent_prob>` on the main games. `rollout` = `mcts:SIMS:rollout`. `prev` = the accepted net before the current best (`mcts:SIMS:NET[,mix]`), or rollout if there is none. Anything else is passed as an agent spec. |
| `opponent_prob` | `0.2` | Tier 3 | used only with `opponent` |
| `full_by_kind` | `0` | I6 | `1`: `--full-by-kind` |
| `full_prob_minor` | `""` | I6 | `--full-prob-minor P` |
| `skip_confident` | `""` | I6 | `--skip-confident X` |
| `policy_target` | `""` | I5 | `--policy-target visits\|improved` |
| `net_opts` | `""` | speed / Tier 2 | appended to every net agent spec (self-play, value-only, gate, opponent `prev`): e.g. `blas=1,fastdet=1` (faster evals and determinization) or search keepers such as `qnorm=1`. The rollout bootstrap and anchor are unchanged |

**Training-device keys.** Same storage rule as the self-play keys (kept out
of `config.json` and the ledger's `config` unless set; the flag is passed to
`train.py` only when set), so a run that sets neither trains exactly as
before.

| key | default | effect |
|---|---|---|
| `device` | `cpu` | `mps`: `train.py --device mps`, training on the Apple GPU. Batches are still built in numpy and card dropout drawn from the CPU torch RNG, so the batches and masks match a cpu run; all files written (`train_state.pt`, `best.pt`, `final.pt`) hold CPU tensors, so resume works across devices and `export.py`/parity are unchanged. Not bit-identical to cpu (float rounding; fused AdamW). `train_threads` still sets the CPU threads used for batch work. |
| `train_prefetch` | `0` | N > 0: `train.py --prefetch N`, the next batches are built in a background thread and the records read with N threads; the same batches in the same order (bit-identical on cpu, resume included). Use with `device=mps` (e.g. 8), where reading the records is the bottleneck. |

`tools/ab_train.py --device mps [--prefetch N]` passes the same flags to every
arm's `train.py` run.

Value-only dirs are named `g*`, like other replay dirs, so `train_forever`'s
pruning counts them in the window.

**SPRT gate (`gate=sprt`).** The gating arena against the best is played in
chunks of `sprt_chunk` blocks into the same `arena-best.jsonl` (the arena
resumes from it, so an interrupted gate replays nothing). After each chunk:
x_i = the candidate's mean win share in complete block i (blocks below the
chunk end only, so a resumed gate reproduces the same trace), s = the
observed SD of the x_i (floored at 0.02), and a normal-approximation SPRT,
LLR = (p1-p0)/s² · Σ(x_i - (p0+p1)/2), Wald bounds ±ln(0.95/0.05) = ±2.94
(α = β = 0.05). Accept at LLR ≥ 2.94, reject at ≤ -2.94, else play the next
chunk; at `sprt_max_blocks` accept iff mean > p0. Looking only once per
chunk makes it slightly conservative. The decision and every look are in
`work/genN/sprt.json` and the ledger row (`sprt`).

**Ledger provenance.** Every ledger row also carries `config` (the resolved
run config), `provenance` (commit, dirty files under src/ train/ tools/,
sha256 of target/release and of the run's pinned binaries), `train` (the
exact train.py command, the replay dirs and their game counts, the warm
start, the reservoir dirs and share; also `work/genN/train_cmd.json`),
`gate_mode`, `sprt` and `panel` (null when off).

**Disk alert.** `train_forever --alert-free-gb` (default 30): below it a line
goes into `status.json` `alerts` (once per episode, also in
`supervisor.log`); with `keep_replay=1`, where nothing is pruned, the
supervisor also pauses there. The `--min-free-gb` (4) pause is unchanged.

## 2. Search (`src/mcts.rs`)

- **PUCT + max^n.** Each node stores, per child, a visit count and a summed
  value *vector* (one utility per seat). Selection at a node uses the entry of
  the seat that moves there: `Q + c·P·√N/(1+n)`, `c = 1.0`, unvisited children
  at the parent's mean minus `fpu = 0.05`. Dirichlet noise (α 0.5, ε 0.25) at
  the root in self-play's full searches.
- **Determinization: per simulation, not per search.** Every simulation
  starts from a fresh `determinize(root, searcher)`. Why:
  - A single determinization per search plans against one guess of every
    opponent hand and of the deck, and its root statistics are biased toward
    that guess. Averaging across simulations is the same cost and averages
    the guesses inside one tree (single-observer IS-MCTS).
  - The root's legal steps depend only on what the searcher sees
    (`tests/determinize.rs` checks this), so root children are the same in
    every determinization.
  - Nodes store no state: each simulation re-applies the path to its own
    determinization (cheap next to a network evaluation). Opponent nodes can
    see different legal steps in different worlds; a step not seen at
    expansion gets a uniform prior.
- **Chance nodes are sampled.** Each simulation samples the outcome from its
  determinized state (exact for dice; a draw comes from the redealt deck). The
  tree branches on outcomes the *searcher can observe* (dice, tray refills,
  its own draws, goals); outcomes it cannot (an opponent's private draw, a
  face-down tuck) do not branch. So the searcher's own later decisions are
  keyed only on information it would have. Children are keyed by (step,
  observed outcomes, next mover, frame kind).
- **Forced decisions never reach search** (`Config::auto_forced`).
- **Utility** per seat: `(1-β)·win_share + β·softmax(score/T)`, β 0.3, T 8.
  It is a share (sums to 1), so the value head is a softmax over seats. β > 0
  gives a denser signal than wins alone; set `beta` to 0 later in a run if
  you want the pure win objective (changes the training target too).
- **Evaluators.** `rollout` (uniform priors, one random playout: generation
  0), `uniform` (no knowledge, a floor), the net, and the net with `mix`:
  leaf value `(1-mix)·net + mix·playout`. Early value heads memorize game
  outcomes (see §6), and the blend keeps the rollout signal while the policy
  prior sharpens the search. Lower `mix` to 0 once the gate is passed easily
  against the rollout anchor without it.

## 3. Network and records

**Observation** (`src/encode.rs`, `ENCODER_VERSION` 6), always from the
perspective of one seat, built only from `determinize::view` plus public
counts; seats are rotated so relative seat 0 is the observer:

- dense `u8` block (`D_DENSE` = 2664; the net multiplies by `encode::scales()`):
  round, turns, player count, first/active seat, the four goals (64-way
  kind + food mask of a food-in-cost goal), feeder dice (8 faces), pile sizes,
  the sets in play (`Config.sets` bits, Oceania flag), cards held aside /
  drawn for a choice (counts, owner, publicly known), food gained this turn,
  pending tuck/nectar pink windows, round-end / game-end phase, bonus limbo
  and discard counts, Asia's turn bookkeeping (slots with an egg laid this
  turn, food types taken from the feeder this turn, Verditer Flycatcher
  waiting / done), Americas' hummingbird deck / discard sizes, garden stack
  sizes, pending "reset" pink windows and the foods those resets showed,
  Yellow Warbler cards given; per seat: food (6, nectar included), hand size, public
  hand count, bonus count and publicly known bonus cards, cubes left and
  cubes per row (play/forest/grassland/wetland), birds and spaces per row,
  sideways birds, spent nectar per habitat and current nectar majority
  points, eggs/room/cache (and cache by food)/tucks, bird points, goal points
  and current goal counts, nest/colour/predator/flocking/bonus-flag counts,
  end-of-turn pinks, public score, bonus cards copied from a neighbour (count,
  points now), hummingbirds on each habitat's space, the 5 track tokens, the
  track's [hummingbird] spaces, track points, hummingbirds returned this
  turn, Rufous Hornero eggs per habitat; per mat slot: occupied, eggs, room,
  cached, tucked, sideways, first space covered; own bonus cards' current
  count and points, hand summaries (habitats, playable now, food and wild
  icons), own pending setup discards; the pending work: the top frame's kind
  (256-way one-hot, every `Frame`, `HFrame` and `PFrame` variant) and all of its
  parameters in generic fields (subject seat, second seat, seat mask, left /
  min / done / k / min id, min slot, slot, second slot, slot mask, habitat(s),
  three foods, food / nest / bit masks, paid food, flags, two 16-way sub-mode
  one-hots for the frame's sub-enums, play source (12 kinds, with the
  column of a "this column" play) with habitat, egg
  discount and ignored food, wingspan threshold), the mover, and a count of
  the kinds of the frames below the top. Dice rolls for Asia powers
  (`RollDice`) carry their purpose and what the push-your-luck run has kept.
- card rows (≤ 384 per observation) into a table of 23,072 learned
  embeddings, summed (an EmbeddingBag): tray, own hand, opponents' publicly
  known hand cards (per relative seat), discard pile, visible limbo, the card
  named by the decision (or the bird at its slot), own privately known cards,
  each bird by (relative seat, habitat), held-aside and drawn cards this
  seat can see; bonus: own, held aside, the face-up bonus discard pile,
  opponents' publicly known bonus cards (per relative seat), bonus cards each
  relative seat copies at game end (Greater Adjutant / Indian Vulture);
  hummingbirds (their own rows, `N_HUM` per section): garden stack tops,
  covered garden cards, each relative seat's hummingbird by habitat, the
  hummingbird discard pile, the ones Bat Falcon is looking at, and the ones
  this seat returned this turn.
- **New variants break the build.** `encode::describe` (every frame),
  `goal_kind`, the colour/nest maps and every frame sub-enum (`PlaySrc`,
  `DrawDest`, `PinkTrigger`, `GainMode`, ...) are exhaustive matches with no
  `_` arm, as are `mcts::observable` (which chance outcomes the searcher
  sees) and `mcts::outcome_key`. An expansion that adds a frame, sub-mode,
  goal, chance frame or outcome does not compile until it is placed.
- `tests/encode.rs`: a state and its determinizations encode identically
  (hand-swap, held-aside/drawn-swap and random-determinization versions);
  random games with every combination of the implemented sets (picked up
  automatically from `agent::implemented_sets`) encode every decision with
  in-range rows, distinct policy ids and a kind id no other variant shares,
  and must meet ≥ 70 frame kinds; ids are in range, distinct steps keep
  distinct policy ids.

**Net** (`train/model.py` = `src/nn.rs`): dense stem + card EmbeddingBag →
ReLU → 4 pre-norm residual MLP blocks (width 256) → LayerNorm/ReLU → policy
over all `N_STEP_IDS` = 955 step ids (Americas added `Step::Garden(k)` and
`Step::Group(g)`) (Rust computes only the legal rows;
`Step::Seat` ids are rotated), value (softmax over seats in the game), score
(final score / 100, auxiliary). 7.1 M parameters (encoder v3; v2 6.9 M, v1 6.1 M), ~90 µs per evaluation on one
core. `train/parity.py` checks Rust against PyTorch on real records
(max abs difference ~3e-7).

**Records** (`src/record.rs`, 3,760 bytes with encoder v5, little-endian): magic, encoder
version, game uid, ply / records-in-game, players, mover, the dense block and
card rows, the policy target as up to 64 (relative step id, visit count)
pairs covering every legal step, final win share and score per relative seat,
root value. Only full searches are recorded (playout-cap randomization).

**Loss** (`train/train.py`): policy cross-entropy to the visit distribution
over the legal steps + `value_weight` × value cross-entropy to the utility
share + 0.25 × score MSE. AdamW, warmup + cosine. Validation uses whole
held-out games (uid % 20 == 0), never trained on; `final.pt` holds the
weights with the best held-out total loss (`best_step` in `loss.jsonl`).
Watch `val_value` against `ln(players)` (1.386 for 4p, the uniform guess):
a game's set of card identities is a fingerprint, and with a few thousand
games the value head memorizes outcomes within a few hundred steps (train
value loss falls to ~0.5 while held-out rises). Card-row dropout and weight
decay slow this; more games per window is the real cure.

## 4. Agents and the arena

Specs: `random`, `policy:NET.safetensors` (argmax prior, no search),
`mcts:SIMS:rollout`, `mcts:SIMS:uniform`, `mcts:SIMS:NET.safetensors`, with
options `,c=1.0,fpu=0.05,mix=0.25`.

```bash
target/release/arena --candidate mcts:200:data/runs/core4/nets/gen0005.safetensors,mix=0.25 \
    --baseline mcts:200:rollout --blocks 50 --out /tmp/x.jsonl
```

A block is one deal played once per seat with the candidate in that seat and
the baseline elsewhere. Reported: candidate win share (null 1/players),
centred score (candidate − table mean), points vs baseline, 95% intervals
over blocks.

Gating (`ladder.py`): a new generation becomes the self-play agent if its
win share against the current best is at least `1/players + gate_margin`
over complete blocks. Training always continues from the newest net, accepted
or not; self-play always uses the best. Before any net is accepted the best is
`mcts:SIMS:rollout`, which is also the fixed anchor every generation is raced
against.

## 5. Throughput (M4 Pro, 14 threads, 4 players, core)

| what | rate |
|---|---|
| random playouts | ~13 k games/s/thread (`bin/bench`) |
| self-play, `mcts:200:rollout` (gen 0) | ~11,800 games/h |
| self-play, `mcts:200:NET` (mix 0) | ~14,000 games/h (~11 k net evals/s/thread) |
| self-play, `mcts:200:NET,mix=0.5` | ~5,500 games/h (each leaf also plays out) |
| training, batch 512, 6.1 M params, 8 threads | ~50 steps/s |
| arena, both sides searching, 200 sims | ~3,500 games/h |

Promo-pack smoke run (2026-12-01, `--sets all`: every set and the six
promo packs, 4p, encoder v6): `mcts:30:rollout` self-play ~8,650 games/h on
4 threads (593 decisions/game, 294 records/game); a 30-step training run on
its records. Encoder v6 adds the promo power frames (`XFrame`, kinds from
`PX0` = 200; `N_FRAME_KINDS` 320), the known deck-top and discard-top cards,
shared and given bonus cards, cached goal tiles and the promo pink windows.

All-set crash hunt and pipeline check (2026-12-01, `--sets all`, encoder
v6): `mcts:30:rollout` self-play hit decisions with no legal step ("cannot
sample empty range" in a rollout) in ~5% of games: Bonelli's Eagle family
paying [rodent] with cards ignored Rock Ptarmigan's tokens, and a free
(game-end, drawn) Southern Cassowary checked a normal play's food cost; a
determinized fuzz then found Mountain Quail's refill ordered after its egg
choice, and Magenta Petrel's pending card leaking to (and lost by) other
seats' determinizations. After the fixes, 13,200 all-set self-play games ran
with no failure (`mcts:30:rollout`: 8,000 at 4p, 1,500 each at 2p/3p/5p;
`mcts:100:rollout`: 700 at 4p), and the determinized fuzz (`--det 10`,
4,500 games, ~874,000 playouts) found nothing more. Export and Rust/PyTorch
parity with `rs/train/.venv` (2.3e-7 / 3.1e-7) and a two-generation
`ladder.py` loop ran end to end with every set.

Americas smoke run (2026-12-01, all five sets, 4p, encoder v5):
`mcts:30:rollout` self-play ~14,000 games/h (606 decisions/game, 296
records/game: the hummingbird actions add ~50% decisions); a 40-step
training run on its records. Not run: export / Rust-PyTorch parity (this
machine's Python lacks `safetensors`).

Asia smoke run (2026-12-01, core+european+oceania+asia, 4p, encoder v3):
`mcts:50:rollout` self-play ~11,300 games/h (436 decisions/game, 228
records/game); a 60-step training run, export and Rust/PyTorch parity
(3.4e-7), then `mcts:30:NET,mix=0.5` self-play on core+asia, end to end.

Expansion smoke run (2026-12-01, core+european+oceania, 4p, 100 sims,
encoder v2): rollout self-play ~16,000 games/h (435 decisions/game, 219
records/game), `mcts:100:NET,mix=0.5` ~10,800 games/h; 300 training steps
of 256 in ~5 s; Rust/PyTorch parity 3.8e-7; two generations end to end in
under a minute each.

Games average ~390-410 decisions (all seats) with search-driven play; half
are recorded (~200 records/game).

A default generation (3,000 games at mix 0.5, 3,000 steps, 50 + 25 arena
blocks) is ≈ 33 + 1 + 5 ≈ 40 min, so **~35 generations/day**; the 6,000-game
bootstrap adds ~30 min once. With `mix` 0 self-play is ~2.5× faster (~20 min
per generation). A meaningful run, by the Tzolk'in campaign's experience and
the data needs seen in §6: on the order of 50-100 k games before the value
head is trustworthy without the rollout blend, i.e. **1-2 days** for the first
clear gains over the rollout anchor and **several days** to plateau; let
`--patience` decide.

## 6. The proof run (2026-11-30)

`ladder.py init --run proof --bootstrap-games 3000 --games 1000 --steps 1500
--arena-blocks 30 --anchor-blocks 20`, then `train_forever.py --run proof
--max-gens 2`. After gen 2 the training defaults were changed
(regularization, `mix` 0.5) and the run continued to gen 4 with
`gate_margin -0.05`. Durability was exercised on an earlier smoke run: SIGINT
to the supervisor at 149/400 self-play games; the in-flight games finished
(180/400, all flushed), every process exited cleanly (130), and the same
command resumed with only the 220 missing games.

| gen | trained on | val policy / value (uniform 1.386) | vs best | vs rollout anchor |
|---|---|---|---|---|
| 1 | 3,000 rollout games | 1.122 / 1.292 (best 1.11 at step 100) | rejected (win 0.075, mix 0.25) | centred -12.5 |
| 2 | 4,000 | 1.129 / 1.303 | rejected (0.133) | centred -14.3 |
| 3 | 5,000, new regularization, mix 0.5 | 1.132 / 1.183 | **accepted** (win 0.319±0.090 vs rollout) | centred -1.6±1.7 |
| 4 | 6,000 incl. 1,000 by gen 3 (first net self-play) | 1.104 / 1.155 | accepted (0.229±0.069 vs gen 3; would be rejected at margin 0) | win 0.231, centred -3.3±3.4 |

Other measurements (25 blocks = 100 games each, 200 sims):

- the loss goes down: training loss 2.25 → 1.67 (gen 1), held-out value loss
  from 1.386 (uniform) to 1.06-1.15, held-out policy cross-entropy 1.14 → 1.10;
- `policy:gen1` (a raw net, no search, smoke run trained 600 steps) vs
  `random`: win 0.54±0.09 (null 0.25), centred +6.3±2.4;
- `mcts:200:gen4` (mix 0) vs `mcts:200:uniform`: win 0.95±0.04, centred
  +25.8; `mcts:200:gen4,mix=0.5` vs `random`: win 1.00, 57.0 points vs 33;
- but `mcts:200:gen4` without the blend vs `mcts:200:rollout`: win 0.01,
  centred -17.5: **the value head alone is not yet better than one random
  playout**. Rollout MCTS is a strong teacher here (66.6 points vs random's
  ~25); the early generations live on `mix`.
- Rust and PyTorch agree to ~3e-7 on every exported net.

The value head memorizes: with 3-6 k games the held-out value loss is best
after 100-450 steps and then rises while the training loss falls to ~0.5. The
regularizers bought 1.094 → 1.042 on the same data; the rest has to come from
more games per window. That is why the defaults bootstrap with 6,000 games,
keep `mix` 0.5 and gate against rollout MCTS.

## 7. Open questions

- **Value head data efficiency.** The main risk. Options if `val_value` stays
  high after ~20 generations: more games per generation (cheaper with
  `--full-prob` lower, which also decorrelates records), train the value on
  fewer positions per game, use the search root value (`root_value`, already
  in every record) as a blended value target, or drop card identities from
  the value path (keep attribute features).
- **When to lower `mix`.** It halves self-play throughput. Suggested rule: try
  `mix 0` in the gate arena every ~5 generations
  (`arena --candidate mcts:200:NET --baseline mcts:200:NET,mix=0.5`); switch
  when the pure net is not worse.
- **Gating.** Default margin 0 against the best; the proof run needed -0.05 to
  continue past gen 3 at 30 blocks (CI ±0.07). With 50 blocks, still noisy.
  Gating could be dropped (`gate_margin=-1`) once the anchor curve is rising.
- **Determinization.** Opponent nodes fuse statistics across their possible
  hands (inherent to single-observer IS-MCTS); a public-hand-aware variant or
  per-opponent trees (MO-ISMCTS) is the next step if opponent modelling
  matters.
- **Expansions.** `--sets` reaches the engine through `Config.sets`
  (European, Oceania, Asia, Americas and the six promo packs are
  implemented; encoder v6 represents them).
  For each new set (Americas, promo packs): place every new `Frame` /
  `PFrame` variant, sub-enum variant, `Goal`, `DrawDest` and `Outcome` in
  `encode.rs` / `mcts.rs` (the build fails until then; kind ids must stay
  unique, the test checks), add dense features for any new public state
  field and card sections for any new zone (always through
  `determinize::view`; extend `tests/encode.rs`'s swap test if the zone is
  private), bump `ENCODER_VERSION`, and start a new run. Fixed sizes that
  may need raising: `N_FRAME_KINDS` 320 (top-level frames 0..64, 56 used;
  power frames 64..200, 134 used; promo frames from 200, 70 used, room for
  80), `N_GOAL_KINDS` 64 (46 used), `N_MODES` 16 per sub-enum,
  `N_SET_BITS` 16 (11 sets), 768 card ids, 128 bonus ids, 6 foods, 8 die
  faces (55 bonus cards used; 40 hummingbird cards have their own ids). Asia's Duet and Flock modes are not
  implemented (RULES-ASIA §AS-1.2); a new player-count range (Flock's 6-7)
  would need the seat blocks revisited (`MAX_PLAYERS` 5). A full discard pile with
  every set may exceed `CARD_CAP` (384), in which case the discard section
  is truncated (none in the v2 test games).
- **Throughput.** Inference is unbatched per thread (one 6 M-param forward
  ≈ 90 µs). Batching leaves across games (as `rs/src/net.rs` does with
  Accelerate) would roughly double search speed at this width.
