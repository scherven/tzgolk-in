## How it was measured

- **Games.** Self-play of c08 (`lab/sp-c08`, 20,000 games) plus 3,000 more of the same kind. 18,000 games train, 1,000 choose the best moment to stop, and **4,000 other games** (322,475 decisions) give every number below. The split is by game and is the same for every net.
- **Intervals** are 95%, from resampling whole games. Differences are paired: both nets on the same games.
- **Explained variance** (EV) of the final result: 0 = knows nothing, 1 = knows the winner at every decision.
- **The recipe** (learning rate, drop-out, averaging of weights) was chosen on 5,000 games with separate tuning games, then kept for all sizes. Weights are averaged over training, and every net stops at its best tuning loss.
- One script does everything and resumes: `mtg/tools/net_study.py`, one row per net in `mtg/data.nosync/lab/net-study/results.jsonl`.
