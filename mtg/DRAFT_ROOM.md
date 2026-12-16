# Draft room

The draft room is one complete limited event, and the unit everything else is built from: training data, evaluation, and later a human sitting in.

```
open packs → 3 × pick-and-pass → each seat builds 40 → Swiss rounds of matches → standings
```

Each seat is driven by a **seat controller**: learned net, phase heuristic bot, random, or (later) a human. The room records everything needed to replay the event exactly and to hand each controller a reward.

Built on phase's `draft-core` and `engine` crates, pinned in `mtg/phase.nosync`. Our code lives in `mtg/room/`, a Rust crate; see `mtg/README.md` for setup and commands.

**As built (differs from the first plan below):** the room uses draft-core only for **pack generation** (`PackGenerator` for sets, `CubePackSource` for cubes). The pick-and-pass loop, Swiss pairing and match play are our own, about 150 lines.
- phase's `DraftSession` reducer carries clocks, seat connections, FIFO flow and server admission, none of which a training loop needs.
- Our loop has a single code path, which makes it easy to keep deterministic.
- `DraftSession` stays the route for a future human seat.
- phase's `bot_pick` and `suggest_deck` are compiled natively by `mtg/phase-bots`, which includes the `draft-wasm` source files by path, unchanged.

## 1. What phase already does (we reuse, not rewrite)

| Need | phase piece | Notes |
|---|---|---|
| Pack contents with real collation | `draft-pools.json` + `PackGenerator` (`draft-core/src/pack_generator.rs`) | sheet weights per set; M10/KTK/ISD/ROE/RTR all present |
| Pod state machine | `DraftSession` + `apply(session, DraftAction, pack_source)` (`session.rs:618`) | pure reducer: `StartDraft`, `Pick`, `SubmitDeck`, `GeneratePairings`, `ReportMatchResult`, `AdvanceRound` |
| What a seat may see | `filter_for_player(session, seat) -> DraftPlayerView` (`view.rs:1502`) | current pack, own pool, pick/pack number, pass direction, public seat info |
| Tournament | `TournamentFormat::{Swiss, SingleElimination}`, pairings and standings in the session | |
| Removing cards from packs | `LimitedSetPool::exclude_removed_cards` (`pack_generator.rs:274`) | reweights sheets after removal; we add our own ban list the same way |
| Heuristic drafter and deckbuilder | `bot_pick` (`draft-wasm/src/bot_ai.rs:133`), `suggest_deck` (`draft-wasm/src/suggest.rs:43`) | `draft-wasm` is a `cdylib`; we include these modules by path or lift them into a small native crate |
| Games | `engine` (`new_game`, `apply`, `filter_state_for_viewer`) | covered in DESIGN.md |

Draft config for our events: `flow = LegacyBarrier` (everyone picks, then all packs pass together, which is the deterministic, simplest flow), `kind = Premier`, `pod_size = 8`, `pack_count = 3`, 40-card decks, basics free.

## 2. Room lifecycle

1. **Setup.** A `RoomSpec` gives: the format (set code, or cube list + pack size), a ban list, 8 seat controllers, the match format, and a single `room_seed`.
2. **Packs.** All 24 packs are generated up front from `room_seed`. The whole draft is then a deterministic function of the seed and the picks.
3. **Draft.**
   - Each step, every seat with a pack gets its observation (§3) and returns one card.
   - The room applies all 8 `Pick`s, and passing follows.
   - 3 packs × 14 or 15 picks gives about 42–45 decisions per seat.
4. **Build.** Each controller gets its pool and returns a main deck (cards plus basics, ≥ 40). The room checks the deck with phase's deck validation, then sends `SubmitDeck`.
5. **Play.**
   - **Swiss**, 3 rounds, through `GeneratePairings`. 8 players means 3 rounds gives a unique 3-0.
   - Each pairing is a match: best-of-1 by default, best-of-3 optional. A Bo3 stores what each player saw in earlier games, for that player's memory (§3).
   - Game seeds come from `room_seed`, the round and the table. Play/draw follows the CR: the loser of the previous game chooses.
   - Results go in through `ReportMatchResult`, then `AdvanceRound`.
6. **Close.** The room writes the event record (§5) and per-seat rewards (§4).

Games inside a round are independent, so a room runs its 4 tables in parallel. Many rooms run side by side, and the runner batches net calls across all of them, as `selfplay` does.

## 3. Observations: only what that human would know

A seat controller gets **only**:

| Phase | Observation |
|---|---|
| Draft pick | `DraftPlayerView`: current pack, own pool (in pick order), pack and pick number, pass direction; plus **seat memory**: every pack this seat has seen this event, with what was missing when it came back (the wheel) |
| Build | own pool; the format's card list (a human knows the set or cube list) |
| Game | `filter_state_for_viewer(state, seat)` and the seat's own game log; plus seat memory: cards each opponent showed in earlier games of this match |
| Between rounds | standings, and the public record of who played whom |

It never gets another seat's picks, pool, or deck, and never any pack it has not seen.

The room enforces this. Controllers are handed observation structs, never a session or `GameState`.

A **contract test** re-randomises everything a seat cannot see: other seats' picks so far, unopened packs, opponents' decks, library order and RNG. It then checks that every observation and legal-action list for that seat is unchanged.

The training **critic** may see everything (the full session and game state), but only inside the trainer. It is never part of what a controller acts on.

## 4. Rewards per seat

- **Game decisions:** that game's win or loss, +1 / −1. This follows TRAINING_LESSONS: no blended score.
- **Deck build:** the seat's match win rate for the event.
- **Draft picks:** the same event match win rate, shared by every pick, plus the pick-time shaping from the deck-strength critic (DESIGN.md §2.3).
- **Rank-based alternative**, if a pure match win rate is too noisy: the final Swiss record, 3-0 down to 0-3, mapped to a fixed utility. It is still a single number.

**Variance.** One event gives each seat only 3 matches. To make picks learnable:

- **Replay the build.** A finished pool can be rebuilt and replayed against a fixed gauntlet of decks many times, without redrafting, so the reward for a pool gets an average over many matches.
- **Counterfactual decks.** The same seat's pool is played by the frozen play net under several builds. Build quality is then judged against its own alternatives.
- **Paired rooms.** The same `room_seed` with one seat's controller swapped. The difference in that seat's result measures the controller, with the packs held fixed.

## 5. Records and replay

One event record per room:

- `room_seed`, `RoomSpec`, and the phase commit hash;
- every pick as an index into the pack, every deck, and every game as its seed plus action indices.

The whole event replays exactly from this. `replay-check` runs on a sample of every batch.

Draft logs are tiny, about 45 bytes per seat. Game logs follow `selfplay`'s format, about 2 bytes per decision.

## 6. Controllers

- `net:PATH`: learned drafter, builder and player, with search options as in `selfplay`.
- `bot:phase-<difficulty>`: phase heuristic pick, `suggest_deck` and phase game AI.
  - Use it with `determinization_samples > 0` where a fair opponent is needed. At the default 0 it reads hidden cards.
- `bot:greedy-rating`: picks by a fixed card-rating table, for example one fitted from our own results. A cheap anchor.
- `random`.
- `human` (later): a seat served through phase's client. The draft-core view and the engine's viewer filter are the same ones phase's multiplayer uses, so a human gets exactly what a net gets.

Mixed rooms are the normal case: for example, 1 learned seat plus 7 heuristic seats for evaluation, and 8 learned seats with some older generations for training.

## 7. Format handling

- **Ban list per format.** Cards phase cannot run are removed from sheets with the `exclude_removed_cards` pattern, and sheet weights are recomputed. The room records the ban list, so results are tied to it.
- **Sets now:** M10, KTK, ISD, ROE, RTR.
- **Format-specific pieces to check in the stage-0 audit:**
  - KTK: morph and face-down cards (a hidden-information case for the viewer filter); 3-color decks, so fixing lands matter in builds.
  - ISD: double-faced cards. Pack collation has a DFC slot; transforms happen in play.
  - ROE: level up, Eldrazi Spawn tokens, and big Eldrazi with annihilator.
  - RTR: guild mechanics.
- **Cubes:** `DraftSource::Cube`, packs of 15 dealt from the list without replacement. Same room, different pack source.

## 8. Throughput target

- **Draft and build:** negligible next to games. 45 picks × 8 seats is one batched net call per pick step.
- **Games:** a room needs 12 matches, or 12–30 games. The stage-0 audit measures games/sec with no search.
  - Rough budget: at 2 games/sec/core on 12 cores, about 1 room/sec, or roughly 85k events a day.
  - That is enough to start. Imitation from phase bots and search depth are the levers if it is not.

## 9. Build order

1. `RoomSpec`, packs from seed, and the draft loop with `random` and `bot:phase` controllers. Test: replay determinism and the hidden-information contract test.
2. Build step: `suggest_deck` for bots and deck validation.
3. Swiss with games via the engine, phase AI on both sides. Then run 1,000 rooms per set as the stage-0 audit: crashes, stuck games, timing, and card-by-card play counts.
4. Event records and replay-check.
5. Net controllers through the `selfplay` runner, with observation encoders for pick, build and play.
