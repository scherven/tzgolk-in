# Wingspan GUI

A browser front end for the engine: watch agents play, or play a seat against
them. Same approach as `rs/`'s Tzolk'in Lab: a small Rust server on
`127.0.0.1` (plain `std::net`, no new dependencies) serving one HTML page
(`web/gui.html`, vanilla JS) and a JSON API.

## Run

```
cd wingspan
cargo run --release --bin gui -- --open
# or: cargo run --release --bin gui -- --port 8790 --seats human,random,flatmc:8 --seed 5
```

Then open <http://127.0.0.1:8790>. `--help` lists the options. The page is
read from disk on every load, so `web/gui.html` can be edited with the server
running (a copy is also compiled in).

## Playing against trained models

At start-up the server looks for trained nets (`*.safetensors`) under
`data/experiments`, `data/runs` and `data/bench` (or `--nets DIR,FILE,...`),
newest 40 first. Each appears in the seat dropdowns twice: **net search**
(MCTS, 200 simulations, guided by the net, value mixed 50/50 with a random
playout: how the training loop plays) and **net policy** (the net's raw
instinct, no search). Also offered: `greedy3`, and rollout search with
random or greedy3 playouts. **Cards** picks all expansions (what the nets
were trained on) or core only.

**Advice** (key `h`, or automatically on your turns): an advisor of your
choice (any net, rollout search or heuristic) looks at your decision from
your seat's information only and shows its pick (★, green outline on the
board and the button), and why:
- the share of its search each step got and the outlook it found there
  (outlook = 0.7 × win chance + 0.3 × score share, the training objective;
  an even game is 1/players);
- the net's first instinct (policy prior) and whether search overrode it;
- the points and outlook the net predicts for you right after each step
  (averaged over 8 samples of the hidden cards and chance);
- the net's predicted final score and outlook for every player now.
Click a row of the table to play that step. Advice for another seat's
decision needs **Reveal all** (it would use that seat's private cards).

## Using it

- **Watch agents** starts a game where every seat is an agent; **New game**
  makes seat P1 you (and keeps the other seats' dropdowns). Pick 2-5 players,
  an agent per seat, and optionally a seed.
- **Step** (key `s`) makes one agent decision; **Auto** (key `a`) lets agents
  move by themselves at the **Delay** set by the slider; **Run** plays agents
  until a human decision or the end; **Undo** (key `u`) takes back one step
  (in play mode: back to your last decision, agents' replies included).
- On your decision, the legal steps are highlighted on the board (orange
  outline): click a hand card to play it, a row header to take that row's
  action or to play into that habitat, a die to take it (the
  invertebrate/seed die has two halves), a mat bird to lay/remove an egg, a
  food token to pay it, the tray or Deck to draw. Every step is also a button
  in the Decision panel (keys `1`-`9`), with the engine's `Debug` text
  beside the label; hovering a button highlights its board target. In watch
  mode you can also click a step to choose it for the agent.
- Play mode shows the board through your seat's eyes (`determinize::view`):
  opponents' private hand cards are card backs, their hidden bonus cards are
  counted and their bonus points shown as `+?`, and the log shows "(a hidden
  choice)" / "draws a card" for what you could not see. **Reveal all** turns
  this off. Watch mode shows everything, including the frame stack.
- Shown: each mat (birds with points, eggs/limit, cached food, tucked cards,
  power encoding; hover a card for its full stats), food, action cubes,
  hands, bonus cards (current count → points), birdfeeder, tray, deck /
  discard / bonus-deck counts, round / turn / active / first player, the four
  goals with each player's count and points (scored, or "if the round ended
  now"), the score breakdown, and a log of every step and chance event.
- **Replay**: the bar under the header steps through every position of the
  game so far (◀ ▶ or ←/→, searched decisions with ◀◀ ▶▶ or shift+←/→,
  Home/End). At a searched decision the Decision panel shows what the agent
  considered: visits, Q, prior per step and the step it chose. With **audit
  new games** on, each search is also re-run with another seed on the true
  state (B) and on a re-dealt world (C); a search that peeked at hidden cards
  would agree with B more than with C. **Only what P_ could see** draws the
  board from one seat's view.
- **Follow** a player (the Follow menu or ☆ on a board): that board goes on
  top, next to the Decision panel. When following one fixed player, **◀ P_'s**
  / **P_'s next decision ▶** (keys `[` / `]`) jump to that player's previous
  / next real decision (more than one legal step).
- **Hover cards**: hover any bird (on a board, in the tray, in a step or the
  log) for its full card, the bonus cards it counts for, and its **AI rating**
  (below). Hover a bonus card (a player's chips, or a bonus name in text) for
  what it counts and scores, in our own words, and which of that player's
  birds qualify.

- **Hummingbirds (Americas)**: each row ends in a hummingbird space, the
  board shows the player's hummingbird track (token per column, ✦ = space
  that gives another hummingbird action, outline = highest space reached),
  and the header shows the garden (top of each stack) and the hummingbird
  deck. Hover a hummingbird for its benefit. Nectar spent per habitat
  (Oceania) is shown in the row headers; the score table adds nectar
  majorities and the track.
- **Cards** (header) picks the expansions for a new game, one by one. The v2a
  nets were trained only on games with every expansion.

### AI bird ratings

`python3 tools/bird_rank.py --run RUN` plays games with that run's best net
in every seat, with the run's own card sets, through `src/bin/birdrank.rs`,
then rates each bird (`play` is resumable and Ctrl-C keeps finished games;
`rank` alone re-rates from the games so far; `list` shows every rating).
Ratings are kept per run, so per card-set combination:
`data/birdrank/RUN/NET/ranking.json`, and `data/birdrank/by-sets/SETS.json`
for the newest rating of each combination. `GET /api/birdrank?sets=SETS`
serves the one for the game's sets, else the all-expansions one (the hover
card then says so); reload the page to pick up a new rating. Each scale is a
percentile among the birds with data (100 = best); the docstring of
`tools/bird_rank.py` says what each one measures. Build the binary with
`cargo build --release --bin birdrank` (while a training run uses
`target/release`, build into another `CARGO_TARGET_DIR` and pass `--bin`).
Which runs exist and why: `RUNS.md`, `python3 tools/runs.py`.

## Code

- `src/ui/session.rs` — one game: seats, log (with private/public text),
  undo, and `snapshot()` → the JSON the page draws.
- `src/ui/describe.rs` — text for frames, steps, chance outcomes, goals,
  powers. Every match has a `Debug` fallback, so new frames/steps/powers from
  later engine work render without changes here (just less nicely).
  `tests/gui.rs` (`every_decision_has_readable_text`) fails when a frame the
  engine reaches falls back to `Debug`; `cargo run --release --example
  describe_survey -- 3000` lists what falls back or is labelled generically.
- `src/ui/agent.rs` — the `Agent` trait (`choose(&state, seat, &legal) ->
  index`), `RandomAgent`, `FlatMc` (flat Monte Carlo over determinized random
  playouts), and `make(spec)`. **To add an agent** (e.g. MCTS): implement
  `Agent`, add an arm to `make` and a line to `SPECS` (the page's dropdowns).
- `src/ui/advice.rs` — the advice panel's numbers.
- `src/ui/json.rs` — a tiny JSON writer (no serde).
- `src/bin/gui.rs` — the HTTP server.
- `web/gui.html` — the page.
- `tests/gui.rs` — headless: whole games through the session, snapshots at
  every step, play-mode privacy, undo, the flat-MC agent, readable text for
  every decision.

The only change to existing engine files is `pub mod ui;` in `src/lib.rs`.

### API (all JSON; parameters in the query string; add `reveal=1` to see everything)

| | |
|---|---|
| `GET /api/cards` | static bird / bonus tables, food / habitat names, agent specs |
| `GET /api/state[?at=K&as=N\|mover]` | the snapshot (at history position K, seen by seat N) |
| `GET /api/birdrank?sets=S` | the AI bird ratings for card sets S (`data/birdrank/by-sets/`), else for all sets, else `{}` |
| `POST /api/new?seats=human,random,flatmc:8&seed=N&sets=all[&audit=1]` | new game (2-5 seats; separate seats with `\|` when a spec has options) |
| `GET /api/advice?spec=S&sims=N` | the advisor's view of the pending decision (`src/ui/advice.rs`) |
| `POST /api/apply?i=K` | apply legal step K of the pending decision |
| `POST /api/step` | the agent on move takes one step (no-op at a human decision) |
| `POST /api/run[?max=N]` | agents move until a human decision or the end |
| `POST /api/undo[?to=human]` | undo one step / back to the last human decision |
| `POST /api/seat?p=I&spec=S` | change seat I's agent mid-game |

## Not done / known gaps

- Powers are shown as a short description written for the encoding
  (`describe::power_desc`, e.g. "gain 1 seed die from the birdfeeder; you may
  cache it here"), not the printed card text (the data has no card text, by
  design); the colour/timing comes from the card's colour.
- No game record save/load (the replay covers the game in memory only).
- Agents run inside the request; a slow agent (big `flatmc:N`) blocks the page
  until it answers. Fine for the built-in agents.
- If the engine panics on a step, that request fails and the session may be
  left mid-step; start a new game.
- Expansion birds render from the data table already; sideways birds that
  cover two mat spaces are drawn as one ordinary slot until the snapshot
  learns about them.
- Changing a seat's agent mid-game is in the API (`/api/seat`) but not on
  the page; the seat dropdowns apply to the next new game.
