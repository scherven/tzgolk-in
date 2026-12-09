# Brass Lab (GUI)

Watch, replay and question the Brass agents in a browser.

```
cd brass/ai
cargo run --release --bin brass-gui -- --open      # http://127.0.0.1:8795
```

A small Rust server (`src/bin/brass-gui.rs`, plain `std::net`, 127.0.0.1
only) serves this folder and a JSON API. The engine side is `src/gui/`:
- `mod.rs`: the session (line of play, branches, agents);
- `think.rs`: what a net thinks at a decision;
- `view.rs`: state as JSON.

The page files are read from disk on every load, so they can be edited while
the server runs:
- `app.js`: controller;
- `think.js`: decision panel, overlay and chart;
- `board.js`: the map;
- `icons.js`: original SVG icons.

## Seats and nets

Each seat can be:
- you;
- the greedy bot;
- random;
- any trained net, playing its raw **policy** (its most likely move) or
  with **+ search** (Gumbel search, 16 sims).

The server finds nets under `brass/data.nosync/runs/*/nets`.
- "**latest**" means the run's newest net when the game starts. The game
  stays pinned to that exact net, even after the run prunes the file.
- Runs keep every 10th iteration; a few of those are listed too.

## Reading the AI's mind

Every decision a net makes records:
- **policy**: its probability for every legal move. On the board, orange
  rings and lines show where the moves point, with percentages. Hand cards
  show discard odds, and mat tiles show develop odds.
- **predicted final scores** for every player (value head). The value bars
  have a black tick at each player's current VP. The number in brackets is
  the margin over the others' average.
- **value guess** per candidate: the predicted margin right after that move,
  relative to now. It is averaged over 6 re-deals of the hidden cards, so it
  never uses information the player couldn't see. Only the top 12 moves are
  evaluated.
- for search agents: **visits**, **Q** (mean margin found) and the
  **improved policy**.

Symbols in the move table:
- ★ marks the move played;
- ◆ marks the net's own top choice when something else was played.

The family bar shows how the policy splits between Build, Network, Sell,
Loan and the other action types.

Policy and value guess often disagree. Don't read a low-policy, high-guess move
as one the policy "hasn't learnt yet": the value head is usually wrong about
moves the policy never plays, because it never trained on their aftermath, and
the best of 12 noisy guesses is biased upward. `cargo run --release --bin
disagree -- NET` settles disagreements by paired rollouts. On 4p-b #280 the
value head's move won only 3 of the 12 biggest (predicted +8.3 VP, realised
−1.0).

## Checking the guesses

Play-outs give ground truth. Each one re-deals the hidden cards from the
mover's view, then every seat plays the advisor's policy to the end. So a
result means "how this net actually does from here".
- **Test these predictions** (under the value bars) plays the position out
  400 times. It shows each seat's real mean score next to the prediction,
  and flags the value head when it is off by more than the noise.
- **Play out the top moves**, or **test** on one row, plays moves out 200
  times each. Every move uses the same worlds and seeds as the baseline (the
  move played, else the net's choice). The **played out** column is the
  measured margin difference with a 95% interval; it is coloured only when
  the difference is clear.

The **Diagnose** panel looks across the whole game:
- **Scan this game** lists every main decision where the value head's
  favourite isn't the policy's move, biggest predicted gap first. **Play out
  the top 10** settles them and keeps a tally of who was right.
- **Surprising moves** are played moves the advisor's policy gave under 5%.
  Nets' own temperature-1 samples come first.
- **Biggest swings** are the actions after which the mover's predicted
  margin moved most, cards drawn included.

Click any row to jump to that position.

For decisions made without a net (the bot, you), pick an **Advisor**. The
same analysis then runs on demand for any position. The advisor also draws
the **chart** of predicted final scores over the game:
- solid lines are predictions;
- dashed lines are VP so far;
- the vertical lines are rounds.

Click the chart to jump to that point.

## Replays against BrassZero

The **Replays vs BrassZero** menu (header) lists games played through the
bridge with `--record brass/data.nosync/xbench/replays.jsonl`. BrassZero
can't run here (their code stays in `brass/external.nosync`), so the bridge
records every step in our engine's terms. The GUI rebuilds the game from that
record, checks the final scores match, and recomputes our net's analyses.
Their seats show as "BrassZero #788"; pick an advisor to see what our net
makes of their positions.

```
X=brass/external.nosync/brasszero
PYTHONPATH=$X/engine/tools:$X/training:$X/players/search $X/training/.venv/bin/python \
  brass/tools/xbridge/bridge.py --seats ours:net:NET bz:788 bz:788 bz:788 \
  --deals 1 --seed 7 --record brass/data.nosync/xbench/replays.jsonl
```

## Stepping and exploring

Playing:
- **Step** (`s`), **Action** (`a`), **Turn** (`t`), **Round** (`r`) and
  **End** (`e`) let the agents play on.
- **Auto** (space) plays one action every 0.7 s.

Moving through the game:
- the timeline slider;
- ← → for one decision;
- shift+← → for one main action;
- Home and End;
- clicking a log line.

Exploring:
- At any past position, click a move in the table, then **Explore ▶**. The
  game branches there, and the agents play on from your move.
- **Back to the game** restores the original line.
- Clicking a build space or a link on the board filters the move table to
  moves that use it.

**all hands** off hides the hands of non-human seats.
