# xbridge: our agents against bmboucher/wingspan

[bmboucher/wingspan](https://github.com/bmboucher/wingspan) (MIT) is a core-set
Wingspan engine with a self-play-trained 2-player net (release v1.0.0,
"artifact era 1.5"). `xarena` plays our agents against it, **our engine
refereeing**, 2 players, core set, green goals.

## Setup (once)

Their code lives outside iCloud sync:

```bash
mkdir -p ~/Documents/GitHub/ext.nosync && cd ~/Documents/GitHub/ext.nosync
git clone https://github.com/bmboucher/wingspan.git bmboucher-wingspan
cd bmboucher-wingspan && python3.12 -m venv .venv && .venv/bin/pip install -e .
```

`xarena` finds that venv at `../../ext.nosync/bmboucher-wingspan/.venv/bin/python`
relative to `wingspan/` (override: `--py` or `XBRIDGE_PY`).

## Run

```bash
cargo build --release --bin xarena
./target/release/xarena --ours 'mcts:200:rollout,greedy3=0,fastdet=1' --theirs net \
  --pairs 50 --threads 2 --out data.nosync/xarena/NAME.jsonl
```

- A *pair* is one deal played twice with seats swapped. Output: one line per
  game (resumable), `NAME.summary.json` (our win share and score margin with
  95% intervals over pairs), `NAME.notes.jsonl` (every fallback, below).
- `--theirs random` seats their random agent. `--ours theirs` seats their net
  in both seats (calibration).

## How it works

At each decision of their seat, `xarena` sends the state, the frame stack and
our legal steps to `bridge.py` (their venv's Python, one process per thread).
The bridge rebuilds their `GameState` (opponents' hidden hands and bonus cards
resampled from the unseen cards) and runs **their own engine code** from the
point that matches our top frame, with their net deciding: a turn start runs
their whole turn, a lay-eggs frame their egg loop, a brown-power offer their
row activation from that bird, a pink offer their reactor. It stops at the
first chance event (deck draw, tray refill, dice) or the first decision of
another seat. Their choices become plan tokens that `src/xbridge.rs` matches
against our legal steps at this and the next decisions of that seat. Power
sub-decisions reached after a chance event get their decision class with
choices built 1:1 from our legal steps (`GENERIC` in bridge.py).

A decision no plan answers is made by `--fallback` (default `greedy3`) and
logged. Rate in the calibration run: 0.1% of their decisions (mostly an egg
laid by the grassland trade arrow, which our engine orders canonically).

## Calibration (2026-12-03)

Their net against itself, greedy, 200 games each:

| engine | mean score per seat | seats |
|---|---|---|
| theirs (`native_selfplay.py`) | 87.7 ± 1.2 | 87.0 / 88.4 |
| ours (`xarena --ours theirs`) | 87.6 ± 1.2 | 87.2 / 87.9 |

(Their release notes: 88.3 over 100k self-play games.) The bridge does not
measurably change how their net plays.

## First results (2026-12-03, vs their net, greedy)

| ours | games | our score | theirs | our win share |
|---|---|---|---|---|
| greedy3 | 16 | 49 | 96 | 0% |
| mcts:200:rollout,greedy3=0 | 20 | 60 | 91 | 0% |
| mcts:2000:rollout,greedy3=0 | 10 | 75 | 91 | 10% |
