# Adding a game

The trainer, arena, search, game logs, launchd service and progress view are
shared. A new game is one crate, `<game>/ai/`, next to its engine.

## Steps

1. **Copy `selfplay/toy/`** (about 250 lines): one file implementing `Game`, a one-line
   binary and the contract tests. In a real game, keep the engine in its own crate
   (`<game>/`) and put only the layer in `<game>/ai/`.
2. **Action ids.** Give every decision a fixed id below 65,536. The same id must mean
   the same thing in every state, because the policy head has one output per id. Any
   seat-specific ids must be relative to the mover.
3. **Chance.** `new(n, deal)` must play every chance event from `deal` alone.
   - Use `selfplay::chance::shuffled` for decks: the whole order is fixed up front.
   - Use `chance::event` for dice: each roll is keyed by its stream and its count so
     far.
   - `determinize` must resample everything the observer can't see, including the
     fixed future.
4. **Encoder.** One byte per feature, with a scale per feature in the spec, from the
   mover's point of view. Seats are relative to the mover. Bump `encoder_version` on
   any change.
   - `encode_hidden` is what only the critic sees: other hands, the deck.
5. **Score.** `score_scale` is a typical winning margin. `baseline` is optional: an
   exact "score if the game ended now" helps the critic, and zeros are fine. Aux
   targets are optional too, and are where interpretability comes from (score by
   source).
6. **Bots.** If the game has a scripted bot, set `eval_opponent: "bot:NAME"`.
   Otherwise use `"random"`.
7. **Tests.** Make `tests/contract.rs` pass:
   - ids are legal and unique;
   - the observation doesn't change when the hidden information is redrawn;
   - games replay exactly.
8. **Train.** Write a campaign file like `brass/ai/campaigns/pilot.json` and start it
   with `tools/campaign.py` under `tools/service.py`.

## Optional inputs

All are off by default (0 in the spec). The first two are tested by the toy game.

- **Sparse ids** (`n_sparse`, `encode_sparse`, `encode_hidden_sparse`). These are for
  large card pools. Each state lists any number of ids below `n_sparse`, for example
  one id per (card, zone). The net adds up one learned vector per id, so the cost is
  only the cards present. Hidden ids such as other hands feed only the critic.
  - Wingspan: about 24k card-row ids would go here instead of a multi-hot block.
- **Action features** (`d_action`, `action_scale`, `action_features`). These are for
  choices among variable lists of compound options. Each legal action gets
  `d_action` bytes, and its logit becomes `policy[id] + q(state) · a(features)`, a
  pointer-style term.
  - The ids can then be positions in the list (`0..max options`), and the features
    carry the meaning.
  - Tzolk'in: the "Take" bundles would use this, with an id for each position and
    its 96 candidate features.

- **Modes** (`set_mode`). A game can put the same decision to a seat in more than one
  way, e.g. a declaration from a short list or one creature at a time (MTG, see
  `mtg/ai/src/combat.rs`). A net's file names its mode (`ppo.py --mode`), game logs keep
  each seat's, and search asks every seat in the searching net's.
  - Appending inputs for a new mode is safe: older nets load with zero weights on them
    and play exactly as before. Changing or removing inputs is not.
  - Before a long run, **check that the options offered cover the game's legal moves.**
    The first MTG nets trained for 2,000 iterations on a list that cut most attacks and
    blocks.

Shards store ids and features as variable-length rows (CSR). The trainer pads them per minibatch
only, so thousands of options per decision cost memory only for the minibatch at
hand.

## Remaining limits

| Limit | Consequence |
|---|---|
| `scores()` is points only | Tie-breaks are ignored by the reward and the arena |
| At most 65,535 ids and 65,535 legal actions or sparse ids per decision | Shard counts are u16 |

## Fit of the existing engines

**Tzolk'in (`rs/`)**
- *Fits:* all chance is a shuffle at setup, so replay already works; the state is
  `Copy`; and it is already mover-relative.
- *Misfits:*
  - The engine's `Game` struct isn't `Clone` (it holds an RNG and a log), so the
    layer wraps its state, phase and turn instead.
  - There is no determinize, which takes about 30 lines.
  - The f32 encoder must be re-quantised to bytes.
  - It is 4-player only.
  - A global `PRUNE` switch affects move generation.
- *"Take":* uses ids by position plus action features.
- *Size:* about 600–700 lines.

**Wingspan (`wingspan/`)**
- *Fits:*
  - The state is `Copy`.
  - It already has a fixed id table: 955 step ids, made mover-relative by
    `rel_action_id`.
  - Forced moves are applied automatically.
  - Chance is explicit, and determinize exists.
- *Misfits:* chance draws from whatever RNG is passed in, so it needs a dealer, about
  150 lines. Birdfeeder rerolls depend on the moves, so paired deals only partly share
  dice.
- *Cards:* use sparse ids.
- *Size:* about 500–600 lines.
