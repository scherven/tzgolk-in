# The rules floor: built, tested, and what it showed (2026-12-22)

Overnight on the PC (torvolar). Experiment record: `experiments/2026-12-22-mtg-rules-floor/`.

## The short version

- **The floor works, and decisions do reach the net.** In floor mode, every decision with two or more sensible options is handed to the net and recorded for training. Forced moves are played without asking. Checked three ways (below): 3,051 training records = 3,051 open decisions in a 40-game collect, PPO trains on them, and six check-scenarios pass (instant vs sorcery, player vs planeswalker, which target, which mode, block or not).
- **The floor on its own** (forced moves, struck moves, the old heuristic choosing among what's left):
  - beats the old heuristic 66–67%;
  - beats phase's AI on easy decks (57%) but loses to it on human decks (44%);
  - is 17–22 points better than the heuristic against phase in every deck pairing;
  - solves 51 of the 60 benchmark puzzles, against 39 for the heuristic and 50 for phase.
- **Surprise: the old play-steps net (i00080) is still the strongest player here.** It beats the floor 67%, phase 63–69% and the heuristic 78%, even though it misses a land drop on 13% of turns and cancels 5.5 casts a game.
- **Putting the floor around that net doesn't make it win more** (48.7% ±2.2 against the plain net). But it removes the net's blunders: land misses 12.8% → 0.3%, cancels 5.5 → 0 per game, cast/cancel loops gone. It also takes the net from 46 to **54/60 puzzles, the best of anything tested**. The net's blunders were costing less than they looked, and the floor removes them for free.
- **Cost:** self-play in floor mode runs 2.8× fewer games per second (15.3 vs 42.8 games/s, 14 threads), because it looks ahead on every decision.

## What was built

**The floor** (`mtg/ai/src/floor.rs`): rules that play the obvious move, or strike moves that are clearly wrong. It plays each spell or ability out on a copy of the game to see what it does.

| Forced (never asked) | Struck (taken off the list) |
|---|---|
| a spell, ability or target that wins now | a spell/ability/target that does nothing |
| an all-in attack that's lethal however they block | one that leaves the board worse (harmful) |
| passing in upkeep/draw and your own end step | cancelling a cast once begun (any prompt) |
| the land drop when all lands in hand are the same | casting before the land drop (land first) |
| going first; keep/mulligan by land count | a land that lets you cast less this turn than another |
| | an attack that lets their swing-back kill you |
| | blocks that leave you dead when some block saves you |
| | passing main phase 2 with sorcery-speed mana unused |
| | X=0 or a mode/target that does nothing while another does something |

Everything else is left open. If the floor would strike every option, it strikes none.

**Where it plugs in:**

- **Self-play mode 4** (`ppo.py --mode 4`): the net is asked only at open decisions. Forced moves are applied without a record. Combat is asked one creature at a time, as in steps mode.
- **Room agents:**
  - `floor`: the floor, with the heuristic choosing among open options;
  - `floor:random`: the floor, choosing at random among open options;
  - `allin`: a puzzle opponent;
  - any net plus `floor` (`net:play=...,combat=1,floor`).
- **The auditor** notes every traced decision, whoever made it:
  - `floor:X`: the floor's own play;
  - `missed:X`: the floor would have forced something else;
  - `broke:X`: a move the floor strikes;
  - `open:N`: a decision left to the player with N options; this is what a net trains on.
- **The viewer** shows these notes as coloured badges: green floor, amber missed, red broke, blue open.

**Puzzles** (`mtg/puzzles/easy.json`, `medium.json`, `hard.json`, plus `open.json`):

- 20 per difficulty, kept as a benchmark. Each sets up a position, plays it out and grades the result (win, survive, cast, kill, keep alive, power/toughness).
- `room puzzles` runs them. `room games` plays fixed-deck matches.
- Decks: 7 hand-built easy decks (one or two colours, simple cards) and 200 human decks, 20 for each two-colour pair, from the 17Lands deck file.

## Is every decision fed to the net?

- **Self-play collect, floor mode, 40 games:**
  - 4,695 decisions were judged: 3,051 open, 1,268 forced, and the rest narrowed to one option.
  - The training records numbered exactly 3,051.
  - Forced moves by kind: idle-step passes 623, land drops 369, lethal attacks 142, keep/mulligan 94, play first 40.
- **PPO:** two iterations of `ppo.py --mode 4` from the play-steps weights ran cleanly. The Rust/Python log-prob parity was 1.5e-4. Records per game: 66–70 in floor mode vs 103–111 in steps mode.
- **The user's examples, as check-puzzles** (`open.json`): all six pass for every agent.
  - An instant and a sorcery in hand: both stay open; the net picks.
  - A 2/2 that can attack the player or Kaito: open.
  - Abrade with two enemy creatures: the target choice is open. Targeting my own creature and cancelling are struck.
  - Instant or creature; Bushwhack's two modes; block or not at 20 life: all open.
- **In the viewer,** each of these decisions carries a blue **open** badge.

**Not judged:** a triggered ability's own target or mode choice (e.g. an ETB "deal 2 damage to any target") is always left open. Phase's view-for-a-player strips the engine's trigger bookkeeping, so playing a trigger out from a player's view crashes inside the engine (details below). Those choices still go to the net; the floor just doesn't strike harmful ones there.

## Puzzle benchmark (60 puzzles; solved in all 3 runs)

| Agent | Easy | Medium | Hard | Total |
|---|---|---|---|---|
| net i00080 + floor | 20 | 18 | 16 | **54** |
| floor | 20 | 16 | 15 | 51 |
| phase AI (hard) | 17 | 17 | 16 | 50 |
| net i00080 (play-steps) | 15 | 16 | 15 | 46 |
| heuristic | 11 | 15 | 13 | 39 |
| floor + random choices | 20 | 10 | 8 | 38 |

- **Unsolved by everything:**
  - H04: two Burst Lightnings, kick one, for exactly lethal;
  - H05: block, then Bite Down;
  - H06: hold up Essence Scatter instead of casting a creature;
  - H09: Bushwhack's fight mode;
  - M05: double-block to kill a 4/4.
- These are judgement calls the floor deliberately leaves open, which is the headroom a trained net should take.
- **Easy-set misses by the others:**
  - the heuristic misses lethal through blockers and in the air, burns its own creatures, and casts spells that do nothing;
  - phase misses lethal through a blocker, aims removal wrong, and casts a spell that does nothing;
  - the plain net attacks Kaito instead of the player and misses burn to the face.

**Watch them:** dashboard → viewer → run `floor-puzzles` (e.g. `hard-net80+floor.jsonl`, `easy-heuristic.jsonl`). One event per puzzle, labelled `agent | puzzle: passed/3 | what it tests`.

## Games (500 per row, traced; score = wins + half draws, ±1 s.e. about 2.2)

Deck pairings: E = easy decks, H = human decks. "EH" means the first-named agent had easy decks and the opponent human decks.

| Pairing | EE | EH | HE | HH |
|---|---|---|---|---|
| floor vs phase | **57.2** | 59.5 | 44.2 | 43.8 |
| heuristic vs phase (baseline) | 38.2 | 38.0 | 27.6 | 26.6 |
| floor vs heuristic | 67.2 | | | 66.2 |
| net vs floor | 66.8 | | | 67.2 |
| net vs heuristic | | | | 78.4 |
| net vs phase | 68.6 | | | 63.3 |
| net+floor vs net | | | | 48.7 |
| net+floor vs floor | | | | 64.0 |
| net+floor vs heuristic | | | | 78.9 |
| net+floor vs phase | 66.8 | | | 65.2 |
| floor+random vs heuristic | | | | 41.8 |
| floor+random vs phase | | | | 23.4 |

- **Against phase:**
  - The floor is ahead on easy decks and behind on human decks.
  - The floor with easy decks beats phase with human decks (59.5).
  - The floor with human decks loses to phase with easy decks (44.2).
  - So the floor's weakness is complex cards in human decks, which the heuristic choosing among open options plays worse than phase does.
- **Floor + random choices** still reaches 42% against the heuristic: the forced and struck moves carry a lot on their own.

## Mistakes per agent (all games above)

| Agent | games | land missed % of turns | unused mana % of turns | cancels / game | open-board lethal missed | lethal missed (auditor) /100 g | does-nothing casts /100 g | harmful /100 g | swing-back deaths /100 g | blocks that didn't save it /100 g | open decisions / game |
|---|---|---|---|---|---|---|---|---|---|---|---|
| floor | 4500 | 0.2 | 7.1 | 0.02 | 2 of 650 | 0 | 0 | 0 | 0.1 | 0.1 | 29.1 |
| net + floor | 2500 | 0.3 | 8.9 | 0.0 | 1 of 433 | 0 | 0 | 0 | 0.1 | 0 | 32.2 |
| net (play-steps) | 3000 | **12.8** | 10.1 | **5.5** | 13 of 564 | 2.2 | 27.2 | 5.3 | 5.1 | 1.1 | 46.4 |
| phase AI | 6500 | 0.0 | 7.6 | 0.0 | 1 of 1058 | **11.4** | 10.5 | 14.6 | 11.9 | 0.6 | 33.8 |
| heuristic | 4500 | 0.1 | 8.0 | 0.01 | 1 of 527 | **17.8** | **54.2** | **28.8** | 16.9 | 10.8 | 26.4 |
| floor + random | 1000 | 0.1 | 10.1 | 0.01 | 2 of 90 | 0 | 0 | 0 | 0.7 | 0 | 39.0 |

How to read it:

- **Land missed and unused mana** are counted from the board turn by turn, independently of the floor's code. Unused mana means the turn ended with enough untapped lands for a card in hand and nothing was cast. It ignores colours, so it overcounts a little.
- **Open-board lethal** is also independent of the floor's code. The defender had no untapped creature and the attackers' power covered their life; "missed" means the attacker didn't win that turn. A few misses are fogs or instant-speed lifegain.
- **The other columns are the floor's own auditor.** The floor's zeros there are true by construction, not a measurement: the floor can't break its own rules. For the other agents they show which mistakes they make. Phase misses a lethal attack about once every 9 games. In one game it had 8 power against a single 2/3 blocker with the opponent at 4, and attacked with one creature.

## Instants, enchantments and odd cards

Share of drawn (or opening-hand) nonland cards that got cast:

| Agent | creature | instant | sorcery | enchantment | artifact | planeswalker |
|---|---|---|---|---|---|---|
| floor | 87% | 82% | 76% | 80% | 84% | 56% |
| net + floor | 85% | 82% | 76% | 83% | 80% | 73% |
| net | 84% | 86% | 78% | 83% | 76% | 67% |
| phase AI | 85% | 88% | 80% | 76% | 78% | 38% |
| heuristic | 81% | 88% | 74% | 74% | 82% | 54% |

- **Instants:** the floor casts a few fewer than phase and the heuristic (82% vs 88%).
  - It forces a pass in upkeep, draw and its own end step, so it never casts there.
  - It strikes instants that do nothing or harm the board.
  - It holds instants for its main phase or the opponent's turn instead.
- **Planeswalkers** are rare in FDN (136 draws for the floor). Phase casts only 38% of them; nets 67–73%.
- **One card is never cast by anyone:** Legitimate Businessperson. It's in the human-deck sample but not in phase's card data, so it can't be played. That's a data issue; the deck file should drop it.
- **Per-card cast rates and notes by card type** are in `mtg/data.nosync/runs/floor-final/games/metrics-all.json` (`tools/floor_metrics.py`).

## Engine findings (reported, not fixed)

1. **A player's view can't play out triggers.**
   - `filter_state_for_viewer` clears `pending_trigger_firing`, `stack_trigger_firings` and the delayed-trigger counters (server-only state).
   - Applying a trigger's target or mode choice on a view then panics (`triggers.rs:17205`, "pending trigger construction must retain its firing carrier"). Installing a delayed trigger panics too (`triggers.rs:1401`, ZeroProvenance).
   - The floor now skips those and catches any panic as "don't know".
   - A real fix needs phase to offer a way to look ahead from a player's view: an engine change, for upstream.
2. **The play-steps net can loop a free-cast offer forever:** cast Eaten Alive, cancel at the sacrifice cost, get offered again, about 1,400 times, until the 6,000-decision cap. The floor now strikes cancelling at every prompt of a cast, which ends it.
3. **Phase's own AI misses lethal attacks** (11.4 per 100 games by the auditor, above). It also fails the easy puzzles for lethal through a blocker and removal on the right creature.

## Against the decision rule set last night

| Rule | Result |
|---|---|
| ≥ 18/20 easy puzzles | 20/20 ✓ (medium 16, hard 15) |
| missed land drops ≈ 0 | 0.2% of turns ✓ |
| floor-rule violations ≈ 0 | 0 by construction; the independent checks agree (lethal 2 of 650, land 0.2%) ✓ |
| ≥ 60% vs heuristic | 66–67% ✓ |
| at least even vs phase on easy decks | 57% ✓; but 44% on human decks ✗ |

## What I'd do next (your call)

1. **Train a floor-mode net from i00080** (`ppo.py --mode 4 --init play-steps/state.pt`). The net already plays well; the floor takes away its blunders and the forced decisions, so all training goes into real choices. Throughput drops to about 1/3 of steps mode. Two ways to win some back:
   - a smaller look-ahead budget;
   - caching the floor's verdict for identical positions.
2. **Use net+floor, not the floor alone, as the default "old AI"** for evaluation and in the dashboard. It's the strongest player on both games and puzzles.
3. **Grow the hard puzzles** around what everyone fails: burn arithmetic, tricks after blocks, holding up counters, double blocks, modal spells.
4. **The Mac's faster rules engine:** not pulled; nothing here was engine-speed bound except self-play throughput, where the floor's look-ahead dominates.

## Where things are

- **Code** (commits eeb0ef2 … df4c1e7, not pushed):
  - `mtg/ai/src/floor.rs`;
  - `mtg/ai/src/play.rs` (mode 4) and `mtg/ai/src/net_agent.rs` (`floor`);
  - `mtg/room/src/puzzle.rs`, `cli.rs` (`puzzles`, `games --only`) and `game.rs` (auditor, start states, `MTG_ROOM_SLOW`);
  - `mtg/viewer/index.html` (badges);
  - `mtg/tools/floor_metrics.py`.
- **Puzzles and decks:** `mtg/puzzles/` (easy, medium, hard, open, easy-decks).
- **Runs** (trainctl jobs, visible on the dashboard):
  - `floor-final` (all numbers in this report);
  - `floor-eval` and `floor-eval2` (earlier floor versions, superseded);
  - puzzle traces in `floor-puzzles/watch/`.
- **Human deck sample:** `mtg/data.nosync/floor/human-decks.jsonl`.
