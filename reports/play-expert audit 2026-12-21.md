# play-expert audit, 2026-12-21

play-expert ran on the PC from 12-21 13:46 to 21:33: rounds 0–11, with the start of round 12 cut short by the stop. Rounds 0–5 ran with the first settings: 3 epochs, minibatch 4096, this round's games only. From round 6 it ran with the Mac's `cbd8a14` settings: 4 epochs, minibatch 1024, `--window 4` (about 320k rows), and `--anchor init`. The run was stopped on the user's word, gracefully: the finished chunks are kept, and it can resume from round 12.

## Round evaluations vs c08 (800 games each, no search, human decks)

| round | win | margin |
|---|---|---|
| 0 | 0.513 | +0.05 |
| 1 | 0.495 | −0.02 |
| 2 | 0.496 | −0.02 |
| 3 | 0.485 | −0.06 |
| 4 | 0.507 | +0.03 |
| 5 | 0.501 | +0.00 |
| 6 | 0.515 | +0.06 |
| 7 | 0.496 | −0.02 |
| 8 | 0.504 | +0.02 |
| 9 | 0.501 | +0.01 |
| 10 | 0.518 | +0.07 |
| 11 | 0.514 | +0.06 |

Each win rate has a 95% interval of about ±0.021. Only rounds 10–11 lean positive, and neither clears its interval. Over the run, the drift from the start (kl) rose from 0.003 to 0.024, and the value fit (value_ev) fell from 0.34 to 0.23.

## My own games: r011 vs c08

To get independent games, I played 60 traced pods with `mtg run`. Each pod had 4 r011 seats and 4 c08 seats. Every seat drafted with the bridge drafter (draft-c06) and built with the heuristic builder. Play was argmax with no search. The pods gave 486 games between the two nets.

| | r011 | c08 |
|---|---|---|
| wins in r011–c08 games | **0.541** (263/486, about ±0.045) | 0.459 |
| mean top-move probability / entropy | 0.778 / 0.437 | 0.790 / 0.415 |
| casts cancelled after starting | 26.6% of casts | 26.3% |
| own turns with a land in hand and no land played | 7.6% | 8.3% |
| attackers per attack step, and steps with no attack | 1.57, 19% | 1.51, 19% |
| blockers per block step | 0.73 | 0.74 |
| lands left untapped at end of own turn (turns 3–14) | 1.01 of 3.93 | 1.02 of 3.93 |

These are decks the nets weren't evaluated on. On them r011 is ahead, at the edge of significance. That fits the round evals, which show a small gain at most. In style the two nets are almost the same: r011 is slightly less certain and attacks slightly more, and nothing else in the table moved.

## What the games look like

The play is coherent Limited. It curves out, makes land drops on time, attacks into tapped-out boards, and chump-blocks only when it has to. The mistakes I found by reading are shared by both nets:

- **Attacking into a lethal crack-back.**
  - In pods 0:0, r011 was at 6 life and the opponent had two 3/4 fliers. r011 attacked with its only flying blocker and died the next turn, to exactly 6.
  - In pods60 7:4, r011 was at 6 life facing three creatures. It attacked a 3/2 into an untapped 3/4; the 3/2 died, and r011 died the next turn.
  - Neither net seems to count the opponent's next attack before attacking. This is the biggest strength gap I saw.
- **Starting a cast, then cancelling it.**
  - About a quarter of all casts. 80% are cancelled at target selection, often with the cancel at probability about 1. The rest are cancelled at extra costs, mode choice or X.
  - The most cancelled cards are Hidetsugu's Second Rite, Fleeting Flight, Stab, Run Away Together, Fake Your Own Death and Giant Growth.
  - The net picks a cast before it can see the targets, then backs out when they're bad. This costs no game state, but it fills the training data with throwaway rows. It also shows the cast choice and the target choice aren't joined up.
  - Genesis Wave was cast and cancelled at the X choice twice in one game; it was never really cast.
- **Skipped land drops.** About 2% of turns up to turn 12 had a land in hand and no land played. Usually this is harmless, but sometimes it costs a turn of mana.

## Engine refusals (reported, not fixed)

There were 32 notes across all of play-expert's collect chunks, out of roughly 12,000 games:

- 29 are `CastNotCompletable`: the engine offered a cast, then left only CancelCast at mana payment. They cover many cards, e.g. Firebrand Archer ×3, Kellan ×2, Eaten Alive ×2 and Dwynen's Elite ×2.
- 3 are `Divine Resilience`: "action not allowed right now" at priority.

## What I think

- Training to imitate the search's confident choices doesn't help much here. After 12 rounds and about 1M imitated decisions, r011 is at most a few points above c08. Its habits barely changed, including the mistakes search should be fixing.
- The window and anchor change made training bigger, but rounds 6–11 aren't clearly better than rounds 0–5.
- My first guess (that search doesn't look far enough ahead) was wrong; see the next section.

## Search, checked (same evening)

### What play-expert's search actually covers

`sims=32,k=4,end=1,same=1,cs=0.3,frac=0.1` searches only priority decisions: kind 0, meaning cast, play a land, activate or pass. Attacks, blocks, target choices and mulligans are never searched, because `all=1` is off (`selfplay/src/runner.rs`), so the net plays them. Training therefore never saw a search target for an attack or a block.

### Search played for real is much stronger

These are arena games of r011 against plain c08 on the same 100 deals (seed 31, human decks, 200 games each):

| r011 played by | win vs c08 |
|---|---|
| the net alone | 0.475 ± 0.047 |
| search on priority decisions (play-expert's setting) | **0.610 ± 0.051** |
| search on every decision (`all=1`) | **0.605 ± 0.053** |

- Search is worth about +13 points, all of it from priority decisions.
- Also searching attacks, blocks and targets adds nothing measurable. At 32 simulations, searching combat doesn't fix the crack-back attacks.
- Cost: about 20 s per game on 16 threads with search on every decision.

### Its single-decision verdicts are mostly noise

I collected 60 games twice: same games and same net (`play=net`), with only the search's own randomness changed (`seed=2`). Search was on every decision kind (`all=1`) at 30% of decisions. 439 searched positions appear in both runs.

- Where the first search agreed with the net, the second one also agreed 89% of the time.
- Where the first search departed from the net (81 positions), the second search made the same choice only **23 times (28%)**.
- **Land drops:** "play the land → skip it" happened 5 times and "skip → play" 1 time; none of these repeated. Search doesn't know land timing better than the net.
- **Attacks and blocks:** the few departures didn't repeat either.
- **Cast → pass**, i.e. not starting a cast: repeated 4 of 9 times. This is the closest to a real signal.

Why it's noisy: k=4 with 32 sims gives the final two candidates 12 games each, played to the end (win = +1, loss = −1, margin ±2). One of those 12 games flipping moves q by about 0.33, and sigma = (50 + 12) × 0.3 × 0.33 ≈ 6 logits. That makes the improved policy about 99% on that move, well past `--conf 0.9`. So a single flipped game becomes a confident hard target. play-expert imitated those hard targets, which is why the strength search has in play never reached the net.

## Ideas, in the order I'd try them

1. **Fix the distillation, not the search.** Train toward the full improved policy, as soft targets, with a much smaller `cs` (about 0.03–0.05), so a 1-in-12 flip is a nudge and not a 99% target. Drop the hard `--conf 0.9` argmax rule. More rows with soft targets average the noise out; hard targets bake it in.
2. **More simulations per searched position, fewer positions:** `k=2,sims=64` gives each of the net's top two moves 32 games instead of 12. Measure first with the two-seed repeat test above: a setting is good when departures repeat well above 28%.
3. **Keep only targets that repeat.** Search each position with two seeds and train only where both agree. This needs a small Rust change: today `frac` picks positions with the search's own random stream, so two seeds search different positions. Only 439 of the 1434 searched positions here appeared in both runs.
4. **Use search when it plays.** For the bot itself, priority-only search is +13 points over the net, at a cost of seconds per game.
5. **Crack-back attacks.** Searching combat didn't help at 32 sims. Better to show the net the threat: encoder features for the opponent's total power and flying power on their next turn against my life and my untapped blockers. These are general features, not card-specific. Another cheap test is the net agent's existing `combat=2` mode, which lets phase's AI declare attacks and blocks, in a few pods against c08.
6. **Land drops** (about 3% of early turns) and **cast-then-cancel** (26% of casts) don't cost measurable games. Search doesn't fix either, because playing the land now or later, and cancelling or passing, look the same to it. If they matter:
   - a timing-style rule like `mtg_room::timing` that plays a land at the end of the second main phase if none was played, by the rules and not by card name;
   - dropping cast-then-cancel pairs from the training rows.
