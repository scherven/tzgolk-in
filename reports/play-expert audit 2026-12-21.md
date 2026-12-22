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
- My guess at the reason: 32 simulations at a tenth of decisions don't look far enough ahead to catch the crack-back mistakes. When search departs from the net, it's mostly on low-stakes priority and target choices.
- Ideas worth trying instead, cheapest first:
  - Measure how often search changes the attack decision when the swing back is lethal. A quick check of the departures by decision kind on a recent round would show whether search sees these spots at all.
  - Give combat decisions more search, or deeper search, rather than more training rows.
  - Reduce the cast-then-cancel noise, for example by dropping cancelled-cast rows from the training targets.
