## 2. The play net on a set it never saw

**About 60% of c08's edge moves to DSK for free, and most of that is general play, not card knowledge.** c08 was trained on FDN only. Its net was
carried to DSK by card name with `mtg/tools/net_to_set.py`: shared cards keep their rows, new cards get the average row, and every card
still has its rules text. FDN and DSK share only the basic lands, so all DSK cards count as new.

800 games per row (400 deals, each played from both sides), both players with decks drafted by the heuristic, against the heuristic bot:

| Net | on FDN (home) | on DSK (carried) | on KTK (carried) |
|---|---|---|---|
| c08 | **0.771 ±0.026** | **0.669 ±0.029** | @KTKMEAN@ |
| - every card treated as new: average row, own text | 0.745 ±0.027 | (same as above) | |
| - every card treated as new: zero row, own text | @FDNZERO@ | 0.672 ±0.028 | |
| - own rows, no text | 0.749 ±0.027 | | |
| - no card knowledge at all: average row, average text | 0.676 ±0.027 | 0.626 ±0.029 | @KTKBLIND@ |
| - no heuristic score (Test K) | **0.480 ±0.031** | **0.411 ±0.031** | |
| c08 against gae08, the net PPO started from | @FDNGAE@ | 0.544 ±0.028 | |

**All of this was measured in the cut-down game of section 1** (attack with nobody, one or everybody; one blocker on one attacker). It says how
c08's play in that game transfers, not what transfers in full Magic.

- **Test A: middle band** (0.55 to 0.70). Start new sets from the carried net and train a text path that can stand alone.
- **Where the 0.10 between home and away goes** (paired by deal): half of it, 0.051 [0.012, 0.091], also hits the net that knows no cards, so
  it isn't about card knowledge; 0.026 [0.000, 0.052] is the missing rows; 0.026 [-0.017, 0.068] is text that helps less on DSK.
- **Test B: the per-card rows can go.** Treating every FDN card as new costs c08 0.026 ±0.026 at home. Rows and text know the same things: without
  either one it loses about 0.025, without both 0.095 ±0.030.
- **Test C: general play was learned.** On DSK the carried c08 beats the carried gae08 with 0.544 ±0.028 (above 0.50). At home it was 0.612.
- **What it is worth for one set: little.** 0.67 is what a play net trained from scratch reaches after 35 to 40 iterations of 1,000 games on FDN
  (mac-play-dense), 17 minutes on the PC. For many sets and for cubes it is the difference between a net and no net.

### Test K: c08 stands on the heuristic's score

One input of every option is the heuristic's own score for it (action byte 66, `play.rs:499-547`). With the average score in its place, c08 loses
0.291 ±0.035 on FDN and 0.258 ±0.035 on DSK, and is no longer better than the heuristic. Blocks suffer most (same choice as before, 12,000 FDN decisions):

| | All | Priority | Attack | Block | Mulligan | Target |
|---|---|---|---|---|---|---|
| c08 without the score chooses the same | 0.79 ±0.01 | 0.80 ±0.01 | 0.72 ±0.02 | **0.60 ±0.04** | 0.99 ±0.01 | 0.88 ±0.02 |
| c08 chooses what the heuristic scores best | 0.47 ±0.01 | 0.40 ±0.01 | 0.73 ±0.02 | 0.65 ±0.04 | 0.93 ±0.03 | 0.43 ±0.03 |

So c08 isn't a copy of the heuristic (they agree on 47% of the choices), but it reads the board through it. The blind spot of section 1 explains
little: decisions where only the score tells two options apart are 30% of the blocks and carry 22% of the change there, 4% overall (79,551 decisions). By the rule (0.55 or less): every new option
needs a score, or the next net trains without that input. Taking an input from a trained net is a harsh test; @TESTL@
To repeat this for any later net: `net_to_set.py --to set:FDN --no-score`, then an arena against the original.

