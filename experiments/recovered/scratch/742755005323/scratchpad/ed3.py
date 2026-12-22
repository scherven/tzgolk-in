from pathlib import Path
p = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/research/bridge2/02-scorer.md")
t = p.read_text()
def sub(a, b):
    global t
    assert t.count(a) == 1, (t.count(a), a[:60]); t = t.replace(a, b)
sub("""- **Old evidence can hurt.** "Keep every game" (report 01, recommendation 4) is right for games by this run's nets and wrong for the pre-run games. At a small weight they add nothing, at full weight they do harm.""",
"""- **Old evidence can hurt.** The pre-run games add nothing at a small weight and do harm at full weight. Games by this run's own nets are safe to keep. (Report 01 finds the same.)""")
sub("""The luck in S on the final drafter's decks has a variance of about 75/G after G games (50/G among decks from the same packs). I checked""",
"""The luck in S on the final drafter's decks has a variance of about 75/G after G games (50/G among decks from the same packs), in squared win probability. I checked""")
t = t.rstrip("\n") + """

## 8. What looked wrong

1. **Every label, gate and card-swap game was played twice.** The arena seats each deal both ways with the same net on both sides, so the second game is a copy: 115,199 of 115,200 label deals, 48,000 of 48,000 deals of the card-swap pilot.
   - Cost: 56 of the 250 minutes of a cycle (22%).
   - Sampling moves instead of taking the best one does **not** fix it. In a test with sampled moves 33 of 40 deals still ended the same, because both seatings draw the same random numbers.
   - Fix: play one seating per deal. `mtg/tools/gen_selfplay.py` already does. The arena needs an option for it (`selfplay/src/cli.rs`, the loop over seatings). Users: `scorer_gen.py`, `draft_eval.py`, `ablate.py`.
2. **The pilot's error bars are too narrow.** `ablate.json` counts both copies: its unpaired standard error is 0.108, not 0.077. Its docstring also says "final drafter's decks", but it drew from the mixed label file.
3. **Human data shapes the draft reward.** Every fitted scorer copies the allowed deck shapes (16-17 lands, 10-19 creatures, 6-15 cheap spells) from the 17Lands model, at 0.1 logit per card outside them. My `scorer_free.py` copies the same limits by default. On the final drafter's decks the land limits always bind, the creature maximum on 22% of decks.
4. **The play layer never saw a new deck** (also report 01). Its settings pointed at a file the driver did not write. I matched 100,000 of its games to the old deck file. `scorer_free.py` stops when that happens.
5. **The refits were checked only against heuristic decks** (`predicted_gap`). That is the one comparison where every scorer looks good, so nothing showed the chase.

Minutes per cycle (mean of cycles 2-8):

| Play training | Label games | Draft training | Gate | Play check | Total |
|---|---|---|---|---|---|
| 76.8 | 82.1 | 61.6 | 28.9 | 0.9 | 250.4 |

Without label games and gate copies a cycle takes 154 minutes. With a draft pass of 150 iterations instead of 400 it takes 116.

## 9. What I did not check

- **No drafter was trained on the free-label scorer.** That is the test below.
- Label games of cycles 2-8 are not on this Mac. I had the fitted scorers and the counts, not the games.
- Why the pre-run label games are worse. The player, best-move play, or the decks (87% had 16 lands, later label decks 99% 17) could each be the reason.
- The richer scorers learned only from the play run's old decks. A net trained on many games between new decks was not tried.
- Whether the scorer's builder finds the best deck of a pool (report 01, section 7).
- Everything here comes from the game with limited combat options.
"""
p.write_text(t)
