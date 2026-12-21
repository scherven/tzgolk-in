# Bridge run: final analysis (2026-12-21)

The joint draft → build → play run (plan: `BRIDGE_RUN.md`) ran from Friday 12-18 12:09 to Sunday 12-20 11:21. It stopped itself 19 hours early, by its own pre-set rules: the play net had plateaued and two draft candidates in a row were rejected. The PC has been idle since. The PC's trainctl server has not answered the Mac since Sunday evening, so the final evaluation below ran on the Mac, from its mirror of the PC's runs (`mtg/tools/bridge_final.py`, results in `mtg/data.nosync/bridge/final/`).

## Short answer

- **The run worked overall:** one seat of the final agent (trained drafter + final play net) wins **0.892** of its games in a pod of seven heuristic seats. The run's starting agent (pretrained pick net + gae08) won 0.670. Play contributed about +9 of that and the drafter about +13.
- **Both layers stopped improving halfway**, and nothing in the run would have moved them again.
- **Play:** all of PPO's gain came in the first ~1,050 iterations (about 19 h). The next ~900 iterations (about 20 h) added nothing measurable: the final net beats the cycle-2 net only 0.514.
- **Draft:** one real step in cycle 0 (0.663 vs the pretrained pick net), then flat. Two late candidates were worse than the accepted drafter, and the draft froze.
- **Scorer:** once the decks improved, the scorer could separate them only about 2.4 points better than a coin. A reward signal that thin is a likely reason the drafter stopped.
- **Search over the drafter** never beat the drafter itself, so by the pre-set rule, distilling draft search is not the next run.
- **Search over the play net** is the one lever with a large measured gain: +9 points on c01 (`PLAY_NOTHING_REPORT.md`), and +8 on the final net (0.580 ±0.050). The expert-iteration run that trains the net toward it is set up, not started.

## Play layer

Each cycle pulled the PC's newest play net and tested it against the accepted net and the heuristic bot (8,000 deals, ±0.02):

| Cycle | Play iteration | vs accepted | vs bot | Decision |
|---|---|---|---|---|
| 0 | 24 | 0.528 | 0.752 | accepted |
| 1 | 411 | 0.583 | 0.746 | accepted |
| 2 | 1,050 | 0.524 | 0.766 | accepted |
| 3 | 1,200 | 0.494 | 0.757 | accepted (plateau 1) |
| 4 | 1,350 | 0.490 | 0.776 | accepted (plateau 2) |
| 5 | 1,500 | 0.523 | 0.761 | accepted |
| 6 | 1,660 | 0.489 | 0.773 | accepted (plateau 1) |
| 7 | 1,810 | 0.480 | 0.790 | accepted (plateau 2) |
| 8 | 1,960 | 0.495 | 0.769 | plateau 3: play frozen |

"Accepted" only means "not significantly worse"; from cycle 3 on no candidate was significantly better.

**Final ladder** (each accepted net vs the final net c08, 400 paired deals, ±0.025):

| Net | Win vs final |
|---|---|
| start (gae08 i60) | 0.388 |
| c00 (i24) | 0.383 |
| c01 (i411) | 0.466 |
| c02 (i1050) | 0.486 |
| c03 (i1200) | 0.484 |
| c04 (i1350) | 0.487 |
| c05 (i1500) | 0.496 |
| c06 (i1660) | 0.495 |
| c07 (i1810) | 0.506 |

The final net beats the start net 0.612 and c01 0.534. Against c02 it wins only 0.514, inside the noise, and c03–c07 are all within 0.016 of 0.5. All of the gain came by iteration ~1,050.

The PC's own evals agree: vs the heuristic bot the net went from 0.72 (iteration 50) to about 0.78 (iteration 1,950, ±0.035 each), and the i1950 net beats i1000 only 0.545.

## Draft layer

Each cycle trained the drafter 400 iterations against the refitted scorer, then gated it with real games (8,000 play deals judged by the accepted play net):

| Cycle | vs accepted drafter | vs heuristic decks | accepted drafter vs heuristic | Scorer's predicted − real | Search drafter vs heuristic | Decision |
|---|---|---|---|---|---|---|
| 0 | **0.663** | 0.715 | 0.580 | −0.010 | 0.699 | accepted |
| 1 | 0.514 | 0.717 | 0.715 | +0.011 | 0.713 | accepted |
| 2 | 0.500 | 0.725 | 0.717 | +0.006 | 0.697 | accepted |
| 3 | 0.486 | 0.730 | 0.725 | +0.005 | 0.692 | accepted |
| 4 | 0.500 | 0.721 | 0.730 | +0.016 | 0.715 | accepted |
| 5 | 0.496 | 0.727 | 0.721 | +0.006 | 0.685 | accepted |
| 6 | 0.502 | 0.723 | 0.727 | +0.010 | 0.699 | accepted (final drafter) |
| 7 | 0.477 | 0.717 | 0.723 | +0.020 | 0.715 | rejected |
| 8 | 0.459 | 0.727 | 0.723 | −0.000 | 0.707 | rejected twice: draft frozen |

(±0.015 on every real-game number.)

- The cycle-0 step was real: decks from the trained drafter beat the pretrained pick net's decks 0.663, and beat heuristic decks 0.715 instead of 0.58.
- After that, vs heuristic decks stayed at 0.715–0.730, inside the noise, and the head-to-head numbers sat at 0.50.
- The last two candidates were worse than the accepted drafter (0.477, 0.459). More training against the same scorer was making the drafter worse, not better.
- It was not Goodhart in the sense the plan feared: the scorer's predicted margin never missed the real one by more than 0.02 (the freeze threshold was 0.10).
- **Search-profile drafting** (no leak) stayed at 0.685–0.715 vs heuristic decks, never above the trained drafter. By the pre-set rule, distilling draft search is not the next run's main line.

## Scorer

Each cycle refitted the scorer on the newest decks and their real games (about 25,600 held-out games per check). Gain over a coin flip on held-out games:

| Cycle | Old scorer | Refitted |
|---|---|---|
| 0 | 0.045 | 0.046 |
| 1–8 | 0.022–0.026 | 0.023–0.029 |

The refit always helped a little, so every refit was accepted. But after cycle 0 the decks were better and more alike, and deck quality alone predicted the game only about 2.4 points better than a coin. That is the drafter's whole reward signal; it was too thin to climb on.

## Final evaluation (Mac, 2026-12-21)

One seat of each agent vs seven heuristic seats, 1,000 real 8-seat rooms (about 3,000 games each); arenas 2-player, paired deals. Decks in the arenas: the final drafter's.

| Test | Win rate |
|---|---|
| **Pod: final drafter + final play net** | **0.892 ±0.011** |
| Pod: heuristic draft + final play net | 0.758 ±0.015 |
| Pod: pretrained pick net + start play net (gae08) | 0.670 ±0.017 |
| Pod: heuristic draft + start play net | 0.666 ±0.017 |
| Final play net vs heuristic bot (arena) | 0.779 ±0.025 |
| Final play net vs phase:hard (rooms, heuristic drafts) | 0.566 ±0.020 |
| Final play net vs phase:hard with the skip-useless-casts fix | 0.560 ±0.020 |
| Search (32 sims, CRN) over the final net vs the final net | 0.580 ±0.050 |

Reading the pods:
- **Play:** with the heuristic drafting for both, the final play net instead of gae08 is worth +9 (0.666 → 0.758).
- **Draft:** with the final play net, the trained drafter instead of the heuristic is worth +13 (0.758 → 0.892). The gates measured the drafter by deck-vs-deck games under one judge (0.72 vs heuristic decks); in a real pod the drafter's edge is larger.
- **The pretrained pick net is no better than the heuristic drafter** (0.670 vs 0.666), so all of the draft gain came from the run's own training, nearly all of it in cycle 0.
- **Phase:** the final net beats phase 0.566 (c01 managed 0.539). Phase with the no-effect fix is no stronger against it (0.560).
- **Search** over the final net gains +8, matching the +9 on c01. The search target holds on the net the next run would start from.

Not done from the Phase 2 plan: the per-card table (our GIH WR vs 17Lands, pick rate vs ALSA). It is a yardstick only and changes no decision here; it can be added from the pod logs.

## What this means for more training

1. **Play is the bottleneck, and PPO has stopped moving it.** The last 20 hours of play PPO bought nothing, while 32-simulation search with common random numbers over the same net gains about 9 points. Search-guided training (expert iteration) is the next play run.
2. **Draft waits for play.** The drafter is judged by the play net, and with a 2.4-point scorer signal it has nothing to climb. A stronger play net makes deck differences matter more, and only then is another draft cycle worth running.
3. **Draft search is not worth distilling now.** It never beat the trained drafter.

### The expert-iteration run (set up, not started)

Run `play-expert` (`mtg/data.nosync/runs/play-expert`, a trainctl job running `selfplay/train/expert.py`):

- Starts from the final play state (`bridge-play/state.pt`, iteration ~1,966).
- Each round: 1,000 self-play games, moves sampled from the net; 10% of decisions are also searched (32 sims, k 4, playouts to the end, common random numbers, c_scale 0.3).
- Training: cross-entropy to the search's best move on confident searched rows (≥ 0.9 of the improved policy), KL to the round's start net everywhere else, 3 epochs, lr 1e-4. This is the gentle form that worked in Brass, not the pure distillation that collapsed there.
- Each round is evaluated vs c08, 400 deals. Decks: the final drafter's (`runs/bridge/decks/current.jsonl`); no 17Lands data reaches it.
- Fixed today, before it ever ran: expert.py ran MTG nets with an empty card table (log-prob parity off by up to 25 nats). It now loads the table, and checks parity every round (9e-5 in the smoke test).

Proposed stopping rules (yours to change): stop if after 10 rounds the net is not ahead of c08 by more than its interval; stop if parity rises above 1e-3 or entropy climbs above 0.6 (the Brass collapse sign).

It is configured for the PC (CUDA, `{threads}` threads). Before it can start there, the PC's trainctl server has to be reachable again, the PC needs `trainctl.py sync-code mac` and a release rebuild, and the run folder has to be copied over (or moved with `trainctl.py switch play-expert pc`, which also starts it).
