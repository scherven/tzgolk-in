# Play-nothing night: phase's wasted casts, and whether bridge play gets past them (2026-12-20/21)

The question: phase cast Aetherize in its own upkeep (4 mana, no effect). Why? Can it be fixed properly? Or is the bridge's learned play a better foundation?

Everything ran on the Mac via trainctl jobs: timing-ab, argmax-ab, net-vs-phase, search-play, search-play2, search-play3. Data is in `mtg/data.nosync/{timing,argmax,net-vs-phase,search-play*}`.

## Bottom line

1. **Phase's waste comes from how it is built, and patching the symptoms barely moves its win rate.**
   - The cause, from `room probe --why`:
     - phase values a card in hand at a flat ~2.5 points, with no option value;
     - its search looks 3 plies deep, which never reaches the opponent's combat;
     - so pass and "cast now for nothing" score within a few points of each other;
     - then it samples by softmax at T=0.5, so the useless cast wins about 20% of the time at each priority stop.
   - The only fix that gained anything is a simulated "this cast does nothing" filter: **+3 points** (0.515 ±0.017).
   - Picking the top score (argmax), the text timing rules and deeper search (depth 6, 400 nodes) all gained nothing.
2. **Bridge play is already the better player.**
   - The play net (play-accepted-c01) beats phase:hard head-to-head in pods: **0.539 ±0.020**. Draft and build were identical (heuristic) for both.
   - It wastes a quarter as many instants as phase (2.6% vs 9.6% of casts) and beats the heuristic 0.79 on our decks.
   - On the user's question ("is phase a sound base?"): for *play*, no. The net has passed it. Phase stays useful as an engine, a baseline and a source of tactical rules.
3. **Search on top of the net does help, once it is set up right: about +9 points.**
   - What works: Gumbel root search, rolled out to the end of the game, with every candidate judged in the *same* sampled worlds (common random numbers), 32 sims.
   - Against the previous net (c00) it scores 0.625 and 0.710 on two sets of 100 deals. The net alone scores 0.545 and 0.608 on the same deals. Pooled: **0.668 vs 0.576**, 400 games each.
   - Clear dose response on the same deals:

     | Arm | Win rate |
     |---|---|
     | net alone | 0.545 |
     | 16 sims, independent worlds | 0.555 |
     | 16 sims, same worlds | 0.580 |
     | 32 sims, same worlds | 0.625 |

   - Short horizons ("4/10 turns") were neutral. Selfplay's "turns" counts the mover's decisions, and MTG has dozens per game turn.
   - It costs about 30–60 s per game, so this is a training signal (expert iteration), not a way to play.
   - Its limits: search never learned to hold flash creatures (0.01 per game on the opponent's turn). It wins by choosing better among the moves the net already considers, for example fewer instants on its own turn. Plans the net never executes still have to come from training and from inputs.

## What I measured

### Phase fixes (rooms, 4 seats of each arm per pod, FDN, heuristic draft)

| Arm vs plain phase:hard | Result | n games |
|---|---|---|
| `timing` (text rules: flash on the opponent's turn, Aetherize only against attackers, Time Stop only in response) | 0.495 ±0.016 | 3,826 |
| `temp=0` (always the top score instead of a softmax sample) | 0.497 ±0.014 | 4,796 |
| `noeffect` (simulate the cast to resolution, trying every target/mode/choice; strike it if nothing changes) | **0.515 ±0.017** | 3,192 |
| `depth=6:nodes=400:budget=0` (about 4.5x slower) | 0.494 ±0.035 | 792 (stopped at 98 rooms) |

Heuristic, same rules: `timing` 0.508 ±0.006; `noeffect` 0.505 ±0.006 (24k games each). Small but real.

Notes:
- The no-effect check found that phase's most common wasted cast is **Hidetsugu's Second Rite**: cast 26 times in 36 rooms, when it only works at exactly 10 life. The first version of the check gave up at any target choice; the committed version explores the choices (0aa0bda), and that waste went to 0.
- With the rule on, phase's wasted instants fell from 9.6% to about 3%. The rest are probably my scanner missing invisible effects, such as granted indestructible.
- Removing phase's 1.5 s wall-clock cap (`budget=0`) doubles its time per room. Under load the cap cuts its searches short, so **phase's strength depends on how busy the machine is**. That matters for every A/B that has phase in it.

### The play net (rooms and `mtg-play arena`)

| Match | Result |
|---|---|
| net c01 vs phase:hard, pods with the same heuristic draft | **0.539 ±0.020** (2,386 games) |
| net c01 vs phase:hard:noeffect | 0.537 ±0.020 (2,386 games) |
| net c01 + `timing` vs net c01 | 0.499 ±0.010 (the rules add nothing to the net) |
| net c01 + `noeffect` vs net c01 | 0.497 ±0.009 |
| net c01 vs heuristic bot, arena on the bridge decks | 0.791 ±0.034 |
| net c01 vs net c00 (the previous accepted net) | 0.549 ±0.033 |

Wasted instant casts (traced, same seeds):

| Agent | Wasted instant casts | Flash creatures cast on the opponent's turn |
|---|---|---|
| net | 2.6% | 0% |
| phase | 9.6% | 0% |
| phase + timing | n/a | about 80% (forced by the rule) |

Neither agent has learned to hold a flash creature for the opponent's turn.

### Search on the net (Gumbel root search, `search:NET@...`)

| Setting | vs | Search | Net alone, same deals |
|---|---|---|---|
| sims 16, 4 "turns" | net c01 | 0.51 ±0.04 | 0.50 by construction |
| sims 16, 10 "turns" | net c01 | 0.49 ±0.04 | 0.50 |
| sims 16, to the end | net c00 | 0.555 ±0.060 | 0.545 ±0.048 |
| sims 16, to the end | heuristic | 0.808 ±0.066 | 0.791 ±0.034 |
| sims 16, to the end, same worlds, c_scale 0.3 | net c00 | 0.580 ±0.055 | 0.545 ±0.048 |
| **sims 32, to the end, same worlds, c_scale 0.3** | net c00 | **0.625 ±0.052** | 0.545 ±0.048 |
| same, new deals (seed 23) | net c00 | **0.710 ±0.054** | 0.608 ±0.058 |
| same | heuristic | running (search-play6) | 0.791 ±0.034 |

Why search doesn't help:
- **"turns" counts the mover's decisions, not game turns.** An MTG player gets dozens of priority stops per game turn, so "10 turns" looks less than one game turn ahead.
- Even to the end, each of the 4 candidates is judged from only 2–6 random game outcomes.
- Every rollout is played by the net itself. A line the net would never follow up (hold the flash creature, ambush-block) scores the same as the line it already plays.
- Common random numbers fix the noise: every candidate is played out in the same sampled worlds, so the difference between candidates comes from the move, not the luck. Together with 32 sims, this turned search from neutral into +9 points.

Cost:

| Setting | Time per game (6 threads, Mac under load) |
|---|---|
| to-end search | about 33 s |
| 60-decision horizon | about 62 s |
| plain net | under 0.1 s |

## Code (committed, nothing pushed)

| Commit | What |
|---|---|
| 5b512c7 | timing rules |
| 4d2b80d | `room probe --why` |
| 0aaab2a | phase `temp=T` |
| cfc7a5d | no-effect check; phase `depth/nodes/branch/rollout/samples/budget`; fair `determinize` for mtg-play, so Gumbel search no longer sees hidden cards; `MTG_COMBAT_OBS=1` (opt-in combat inputs for the play net: attackers, attacking power and blockers per side) |
| 75ef633 | mtg-play stats count instant and flash casts by timing |
| 0aa0bda | the no-effect check explores every choice |

## Recommendation

1. **Make the net the play base. Keep phase as the engine, the baseline and a source of tactical rules.**
   - Add `noeffect` to phase's baseline arm: it is free, fixes its most visible blunder and is worth +3.
   - Any future phase A/B should use `budget=0` or a fixed node count, so its strength doesn't depend on load.
2. **Next run for play: search-guided training (expert iteration) with `sims=32,k=4,end=1,same=1,cs=0.3`.** This is the measured +9-point teacher.
   - `ppo.py --search` exists and now works for MTG (fair determinize).
   - Use `play=net,frac≈0.1`, so the games stay on-policy and only a slice of decisions pays for search.
   - Collection is slow (about 30–60 s per searched game on 6 Mac threads), so it belongs on the PC, which also has the newest nets.
   - The gate: the trained net must beat c01 and keep beating phase. Then search on top of the new net shows whether there is still room.
3. **Give the net the inputs a gameplan needs.**
   - Combat state (`MTG_COMBAT_OBS`, ready, needs a fine-tune).
   - Next is "what could I do at instant speed with the mana I have open". Without it, holding up a flash creature isn't a visible choice.
4. **Don't pour more time into phase's search settings.** Deeper and greedier made no difference.

## Not done

- **The bridge's final evaluation** (due Monday 06:00) did not run. The PC, which owns the bridge run and its newest nets, does not answer the Mac's trainctl (timeouts all night). It needs the PC, and the eval script is still to be written.
- `net:...+timing/+noeffect` (ffada65) puts the room rules over the play net; both were neutral.
- The trace of phase with argmax was lost when I stopped the depth-6 job early. Argmax was neutral anyway.
