# Wingspan engine — design proposal

Status: **§2–3 state model approved; §5 numeric-table licensing chosen; hands private (Q3). §3 action indexing approved** (2026-11-30). Rules live in `RULES-CORE.md`; this
covers how the engine represents them. It is shaped to tzolkin's search contract
so that a generic `Game` trait can be pulled out later (a separate step).

## 0. Constraints carried over from tzolkin

What tzolkin's MCTS / self-play / training needs (see `rs/src/tree.rs`,
`rs/src/mcts.rs`, `rs/src/record.rs`):

- A turn decomposes into **small sub-decisions**. `legal_steps(state) -> Vec<Step>` and
  `apply_step(&mut state, &Step) -> Transition`.
- `GameState: Copy + Eq + Hash`, with no heap. Nodes store a whole state.
- The policy target is an index into a reproducible, ordered legal-step list.
- Values are one per seat; the max^n backup is perspective-rotated.
- **What tzolkin lacks, and Wingspan needs:** chance nodes, and hidden information
  (determinization). The user decided the engine models both explicitly.

## 1. Crate layout

```
tzgolk-in/wingspan/            crate `wingspan` (rlib + cdylib, like rs/)
  reference/                   rulebooks + wingsearch JSON (gitignored)
  tools/gen_cards.py           wingsearch JSON -> src/data/cards.rs (numeric only)
  src/data/cards.rs            generated: every bird/bonus/goal, all sets
  src/data/powers.rs           hand-written: bird id -> Power encoding (reviewed)
  src/{ids,state,step,rules,power,feeder,score,chance,determinize,encode}.rs
  tests/                       per-rule and per-bird tests, scripted games
  src/bin/{fuzz,bench,tui}.rs
```

`rs/` (tzolkin) is not touched in this phase.

## 2. Game state

- **One `Copy` struct, fixed capacity, no heap.**
  - `MAX_PLAYERS = 5`, with a runtime `n_players` of 2–5 (user decision).
  - Arrays are sized for all expansions from day one. Card ids are `u16`; all
    sets together are ~700 birds.
  - Estimated size is ~2–3 KB. A copy costs ~50–100 ns, and tzolkin's
    whole-state-per-node approach still works.
- **Card locations, not ordered piles.** Each bird card has one location byte:
  deck, tray slot, discard, hand(p), mat(p,row,col), tucked, or out of game.
  - The deck has **no order**. Drawing from it is a chance event, uniform over
    the deck's contents.
  - This removes "clairvoyant deck order" entirely.
  - A reshuffle becomes "discard → deck": a no-op in distribution terms, but it
    is still applied at the right moment (§7.2), because the discard pile's
    contents are public.
- Per-player hand **knowledge**: each card in a hand is flagged *publicly known*
  or *private*.
  - Publicly known: taken from the tray, an Oystercatcher pick, a revealed hunt.
  - Private: drawn from the deck, dealt at setup.
  - This is what determinization resamples.
- Bonus cards work the same way: a location per bonus card, plus the knowledge flag.
- Birdfeeder: the faces of the dice in the feeder, plus the number of dice outside.
- **Pending-work stack**: a fixed-capacity stack of `Frame`s inside the state
  holds the rest of the turn. Examples:
  - "activate forest row from col k"
  - "pink window for seat q"
  - "pay 1 egg then lay"
  - "end-of-turn discards ×n"
  - "Oystercatcher picks: seats remaining"

  `apply_step` pops and pushes frames. This keeps every rule an explicit state
  machine. There are no closures, so the state stays `Copy`, `Eq` and hashable.

## 3. Decisions and chance

```rust
enum Node { Decision { mover: Seat }, Chance, Terminal }
fn node(&GameState) -> Node
fn legal_steps(&GameState) -> SmallVec<Step>          // Decision only
fn apply_step(&mut GameState, Step)
fn chance_outcomes(&GameState) -> SmallVec<(Outcome, f32)>   // exact distribution
fn sample_chance(&GameState, &mut Rng) -> Outcome
fn apply_chance(&mut GameState, Outcome)
fn determinize(&GameState, observer: Seat, &mut Rng) -> GameState
fn observation(&GameState, observer: Seat) -> Obs   // for the net: no hidden info
```

- **Mover is not always the turn holder.** Pinks, "all players" powers and
  Oystercatcher picks hand decisions to other seats. This is the same idea as
  tzolkin's `Phase::mover`.
- **Chance outcomes:**
  - a dice roll is a face multiset (≤ 252 outcomes);
  - a deck draw is one card id (≤ deck size outcomes, uniform);
  - goal tiles, sides and the first player are drawn at setup.
- **Hidden information.** The true state knows every hand. `determinize(observer)`
  resamples everything private to others:
  - the private cards in opponents' hands are swapped with deck cards, preserving
    counts and the publicly known cards;
  - the same for bonus cards.

  The search runs from a determinized root (IS-MCTS style). A sampled deck draw
  is then drawn from the determinized deck, so it is consistent.
- **Granularity.** One `Step` is one small choice:
  - choose action;
  - choose bird from hand;
  - choose habitat;
  - choose payment (enumerated as distinct food multisets after 2-for-1, deduped);
  - choose egg source;
  - lay an egg on a bird, or stop;
  - take a die (face), reset the feeder, or stop;
  - draw from tray slot k, the deck, or stop;
  - activate or skip a power;
  - power-specific choices.

  No step has more than a few dozen options, and most have fewer than 10.
- **Dense action index.** Every `Step` maps to a fixed global id below ~2048 (≈707 birds across all sets + ~100 bonus cards + slots/foods/seats/control),
  `Step::index()`. Examples:
  - "bird card #id" (choose from hand or from the tray)
  - "slot (row, col)"
  - "food type"
  - "seat"
  - "yes / no / stop"

  A net can then use one fixed policy head over that space, masked to the legal
  steps. This is simpler than tzolkin's pointer heads, and the per-node
  legal-list index that tzolkin's records use still works too.
  **Approved 2026-11-30.**
- **Why Wingspan must decompose, when tzolkin could flatten.** A tzolkin
  retrieval bundle is deterministic, so flattening it into one `Choice` loses
  nothing. A Wingspan activation chain has chance events inside it (feeder
  resets, outside rolls, hunts, deck draws). A flat move would commit to later
  choices before the dice are seen, which is wrong, not just wide.
- **Forced canonical ordering where order doesn't matter.** Wherever a sequence of
  sub-decisions commutes, the generator allows only one ordering, so equivalent
  paths don't split search visits or policy targets. Examples:
  - eggs from one lay are placed in non-decreasing slot order;
  - egg-cost payments are taken in slot order;
  - payment is chosen as one deduplicated food multiset.

  Order is *not* forced where information can arrive between steps: taking
  dice (a reset may follow), and drawing from the tray versus the deck (a deck
  draw reveals a card). Each forced ordering is listed in code with a test that
  the set of reachable states is unchanged.

### 3.1 Canonical orders and pruned paths (as implemented)

Forced canonical orders: equivalent sequences reach the same state by one path only.
Each one checks completability, so a canonical prefix can never strand the rest.
- Setup: bird discards ascending by id; food discards in non-decreasing type.
- Paying for a bird: egg removals in slot order; food tokens in non-decreasing
  type, restricted to prefixes of a minimal payment.
- Lay-eggs action: eggs in non-decreasing slot order. The bonus egg continues
  after the last main egg.
- Draws: consecutive tray picks go in ascending id. A deck draw resets the
  order, because it reveals information.
- End-of-turn discards: ascending id.
- Not ordered: dice taken from the feeder. A reset can become available
  between takes, so the order matters.
- European (RULES-EUROPEAN.md): cards paid for [rodent], cards kept from a
  held-aside pile, cards tucked by Ruff / Hooded Crow / Chaffinch: ascending id.
  Birds chosen by Chaffinch / Nutcracker / Lesser Whitethroat: column order.
  Foods discarded by Common Swift family: non-decreasing type. Not ordered:
  round-end (teal) powers (they interact).
- Oceania (RULES-OCEANIA.md): grassland conversions paid in non-decreasing
  order (food index, then card id); foods discarded by "any number" powers and
  cached by Raven / Pigeon: non-decreasing type; Emu's handouts: non-decreasing
  seat; Magpie-Lark's forest eggs: slot order; bonus cards kept or discarded
  several at once: ascending id. Not ordered: Masked Lapwing's dice (the dice
  left matter), game-end (yellow) powers (they interact).
- Oceania state: nectar is food index 5 (`Config::food_mask`), spent nectar
  per row (`Player::spent_nectar`), 8 die faces (`ids::FACES`; a config rolls
  `CORE_DIE` or `OCEANIA_DIE`), per-config mats (`data::OC_*`), the game-end
  phase (`YellowPick`, `GameState::game_end`), `pending_nectar`,
  `tucked_lost`, `bonus_public`. Frames never name a hidden card.
- Asia (RULES-ASIA.md): feeder dice chosen for "roll any die" in
  non-decreasing face order, then the rest from outside (Stop); tray
  discards, tucks from hand or from drawn cards, kept/cached foods and
  Crested Ibis payments (food type, egg slot, card id): ascending /
  non-decreasing; Mandarin Duck's keep, tuck, give in that order; Common
  Tailorbird groups that are dominated, Philippine Eagle's rerolls (always
  reroll every non-[rodent] die) and the type of food a push-your-luck hit
  caches are not choices. Not ordered: push-your-luck rolls and draws (each
  reveals information).
- Asia state: `GameState::laid_turn` / `fed_turn` / `verditer` (this-turn
  bookkeeping), `Player::copied` (copied bonus cards), eggs up to 3 over the
  limit (Asian Koel), the `RollDice` chance frame and the `Owl` / `KeepIf`
  draw destinations (revealed cards).
- Americas (RULES-AMERICAS.md): returning a hummingbird onto an empty
  garden space offers only the first empty space; when a return's column is
  finished the choice is the free "advance any token" (same outcomes);
  Firewood-Gatherer's egg moves, Inca Tern's discards, Yellow Warbler's and
  Sunbittern's keeps, White-Throated Magpie-Jay's birds and cards: slot /
  id order; Bat Falcon's tuck, Keel-Billed Toucan's birds and the food a
  "[invertebrate] or [rodent]" cache takes are not choices. Not ordered:
  hummingbird actions (each can reveal a card or change the garden),
  Southern Lapwing's eggs / cards, Toco Toucan's activations.
- Americas state: hummingbird cards have their own ids (`data::HUMMINGBIRDS`)
  and zones (`GameState::hum_deck` / `hum_discard` / `hum_limbo` /
  `hum_tucked`, the 5 garden stacks with heights, `Player::hum`), the track
  (`Player::track`, `track_side`), "no takebacks" (`hum_returned`), reset
  pink windows (`pending_reset`, `reset_foods`, `actor`), Rufous Hornero's
  placeholder eggs (`Player::hornero`), Yellow Warbler's given cards (`gift`,
  a hidden zone known to owner and giver). Hummingbird frames are
  `Frame::Hum(HFrame)` with steps `Step::Garden(k)` / `Step::Group(g)`;
  chance frames `DrawHum` (always face up) and `PickTrack`.
- Promo packs (RULES-PROMOS.md): Greater Snow Goose's egg moves in
  (source, target) order, sources never receiving; tucks, discards and keeps
  of several cards in ascending id; the cards put back on the deck are
  ordered by the player (top first). Not ordered: Luzon Bleeding-Heart's and
  Northern Pintail's draws (each reveals a card).
- Promo state: known deck-top cards (`GameState::deck_top`, in `deck`, known
  through `Player::seen`; a draw takes them first as a one-outcome chance
  event), the recent discards (`discard_top`; `Frame::RevealTop` when the
  top is unknown), `shared_bonus`, `Player::gave_bonus`, cached goal tiles
  (`MatSlot::goal_tile`, `goal_taken`), promo pink windows (`pending_cache /
  seed / inv / bonus / upgrade`, Merlin's `Player::flock_snap`), `last_paid`
  (Saddleback), `pred_wins` (Yellow-Billed Magpie). Promo power frames are
  `PFrame::Promo(XFrame)`; plays from the tray / from drawn cards / with an
  after-effect are `PlaySrc::Tray / Drawn / Plus`.
- European state: action cubes per row, sideways birds (`MatSlot::wide`; birds
  stay indexed by position, `Player::spaces_in` gives columns), held-aside and
  drawn-for-a-choice cards (`GameState::aside` / `drawn`, hidden zones handled
  by `determinize`), tuck-pink bookkeeping (`pending_tuck`, `eot_pink`).

Pruned paths: legal, but strictly worse than another legal path with the same
effect on every other player.
- A mat bonus after stopping the main gain early. Pay a card for a die you
  could have taken free; pay food for an egg you could have laid free; pay an
  egg for a card you could have drawn free.
- Stopping after paying for a mat bonus.
- Paying the egg bonus or card bonus when nothing can be laid or drawn.
- A payment that contains another valid payment (over-paying).
- Stopping inside a power after `OfferBrown`/`OfferPink` said yes. The "no" at
  the offer is the decline. Likewise no Stop after a pay-then-play payment
  (`PlaySrc::Paid`) unless no bird can be played.
- European pay-then-play: payments after which no bird can be played (except
  an egg while an egg can hurt, E17); Oceania tray reset with deck and discard
  empty (O6).
- Expansion choices offered only where they can matter: per-egg declines
  (`LaySome`, `LayPick`, `LayNest` Stop) only while `egg_can_hurt` (E17); the
  [seed] source (`SeedSource`) only while a food-in-supply goal remains (E4).

Play a bird: the action is chosen by naming the bird (`Step::Card` at
`ChooseAction`). Naming it reveals the card. This also guarantees that a
determinized opponent who "chose to play" still has a playable bird.

Setup is simultaneous: chosen discards are only marked (`Player::seen`,
`setup_food`, `bonus_seen`). Every player's choices apply together at
`SetupDone`, so later seats learn nothing from earlier ones.

## 4. Powers

- A closed `Power` enum of ~40–60 parametrised effects covers core, for example:
  - `GainFeeder { food: FoodSet, cache: CacheMode }`
  - `TuckThen(Benefit)`
  - `Hunt { below_cm }`
  - `RollOutside(Food)`
  - `AllPlayersLay { nest, bonus_second: bool }`
  - `Move`
  - `Repeat(RepeatKind)`
  - `PlayAnother(Habitat)`
  - …

  Expansions extend the enum.
- `powers.rs` holds the per-bird table. Each entry cites the power text and any
  rulings that shaped it, as a comment.
- An **agent review** checks it bird by bird against the power text and rulings.
- A generated test asserts that every bird in the selected sets has an entry.
- Each power runs as frames on the pending stack (§2). Each power has its own
  unit test.

## 5. Card data and licensing — decided: (a) numeric table only

`tzgolk-in` is a **public** GitHub repo. The rulebooks are Stonemaier's and stay
gitignored no matter what. The wingsearch JSON is GPL-3.0. Options for what gets
committed:

- (a) Commit a generated **numeric** table (names, points, costs, habitats,
  nests, eggs, wingspans, bonus flags), with no power, flavor or rules text.
  Power behaviour lives only in our own Rust encodings.
- (b) Commit nothing derived. The table is generated at build time from local
  `reference/`, so the crate only builds on machines that have it.
- (c) Make the repo private, or move Wingspan to a private repo.

## 6. Verification plan

1. Rules tests: one test per numbered rule in RULES-CORE.md, named after it.
2. Per-bird power tests, generated from a scenario harness.
3. A fuzz binary: random and greedy playouts over millions of games, checking
   invariants after every step:
   - card conservation;
   - egg limits;
   - a cube count that matches turns taken;
   - a feeder that is never empty;
   - every legal step applies without panic;
   - determinize preserves the observation.
4. Independent agent reviews of each module against RULES-CORE.md, using fresh
   reviewers that are given the code, not my conclusions.
5. Expansions follow the same loop, one at a time, after core passes.
