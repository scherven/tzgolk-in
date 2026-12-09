# brass-ai: the Brass layer

Implements `selfplay::Game` on the `brass` rules engine.

- `src/actions.rs`: a fixed table of 1,702 action ids. Build is keyed by (slot, industry,
  card class).
- `src/encode.rs`: the mover's public observation, 1,570 bytes. It includes
  engine-computed connectivity: networks, merchant reach per good, coal distance and
  beer reach. Also the critic-only hidden input: other hands and face-down cards.
  `ENCODER_VERSION` must be bumped on any change.
- `src/dealer.rs`: all chance comes from a deal seed (paired deals, exact replay).
  Determinization redraws the future.
- `src/greedy.rs`: a one-ply greedy bot, used as the evaluation floor.
- `src/lib.rs`: the `Game` impl. Score = final VP. Baseline = VP if the era ended now.
  Aux targets = VP by source (6 industries, links, other), VP at the end of the Canal
  Era, final income and money.
- `tests/layer.rs`: the pre-flight checks:
  - action round trip and uniqueness;
  - no hidden information in the observation;
  - exact replay;
  - a deal fixes the cards whatever is played;
  - uniform dealing;
  - invariants;
  - VP by source adds up.

```bash
cargo test --release --offline
```

```bash
./target/release/brass-sp arena --a bot:greedy --b random --deals 400
```

## Stage-1 pilot (running since 2026-12-09 00:19, ends about 08:19)

Running from `brass/ai/pilot.py`, which `campaigns/pilot.json` with the generic
`selfplay/tools/campaign.py` now replaces. Use that for future runs. Note that it keeps
its deadline in `brass-pilot.stop_at`, not `pilot.stop_at`.

Two 2-player runs train side by side for 8 hours, differing only in the critic:
- `pilot-a`: plain critic;
- `pilot-b`: residual over "VP if the era ended now".

Data goes to `brass/data.nosync/runs/`. Every 25 iterations each run is evaluated
against greedy and against the latest panel net, on 200 paired deals.

```bash
python3 selfplay/tools/watch.py brass/data.nosync/runs/pilot-a brass/data.nosync/runs/pilot-b
```

```bash
python3 selfplay/tools/service.py stop brass-pilot
```

To start it again (it resumes, and keeps its original deadline):

```bash
python3 selfplay/tools/service.py start brass-pilot --log brass/data.nosync/runs/pilot.log -- /usr/local/bin/python3.12 selfplay/tools/campaign.py brass/ai/campaigns/pilot.json
```

Measured:
- about 6 s per iteration per run (1,000 games each);
- about 610 games/s collection on 6 threads;
- Rust/PyTorch log-prob parity about 1e-6;
- about 180 KB of game log per 1,000 games;
- noise floor of the paired arena: ±3.9 VP at 100 deals, ±1.6 at 400.

Next, after the pilot:
1. Compare A and B.
2. Run the early-abort checks: the Pass/Loan/Scout share, and whether it beats greedy.
3. Measure the search slope:

```bash
brass-sp arena --a search:NET@64 --b net:NET --deals 400
```
