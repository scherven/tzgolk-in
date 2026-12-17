# Draft: learned scorer + search, 36-hour plan (from 2026-12-17 evening)

**Goal:** ultimate draft strength. RL on the 17Lands deck model makes decks that lose real games (43–47%, `reports/Mac experiments 2026-12-17.md`). The direction to test:
- learn the scorer from our own games;
- pick by searching with that scorer;
- later, train the pick net on the search's picks and repeat.

## Questions this run answers
1. **Can we learn a scorer, and how many games does it take?** Fit on our games, scored on held-out batches against the 17Lands model. If it can't beat the 17Lands model on our games, the deck signal is too weak and we rethink.
2. **Does search help in real games, and does it grow with more search?** Search at 0 / 8 / 32 / 128 simulations per pick, with the 17Lands model and with the refit scorer. Each reports predicted gain (scorer margin) next to real gain (judge games).
3. **How tightly are the play net and the scorer coupled?** A fixed set of pools is relabelled at the end by the play net trained part-time during the run. If the two rank decks alike, play and draft can be trained apart. If not, each draft round needs a play round.

## Code (Mac, commit 07c6768 and the next)
- `DraftGame::determinize`: search samples the packs it hasn't seen. Other seats' pools are kept as they are, a small leak to fix later.
- `arena --results FILE`: per-game results, no log replays.
- `mtg/tools/scorer_gen.py OUT PLAY_NET`: resumable batches.
  - Drafts come from mixed drafters: sampled imitation, imitation vs sampled, the heuristic bot vs sampled.
  - The builder builds a deck from every pool; basics fill it to 40.
  - The play net plays each deck about 8 times against others from the same batch.
- `mtg/tools/scorer_fit.py GEN_DIR... --out MODEL.json --report R.json`:
  - Bradley–Terry refit of the deck model's form (card weights, colour count, shape bins), which mtg-ai loads as `MTG_DECK_MODEL`.
  - Held out: every 10th batch.
  - Reports a learning curve and the 17Lands model on the same held-out games.
- `mtg/tools/draft_eval.py OUT ARM_SPEC JUDGE_NET`:
  - Any drafter (e.g. `search:PRE@sims=32,k=4,end=1,same=1,norm=0.02`) in one seat vs the pretrained drafter.
  - The judge net plays the decks; the result is the arm's real win rate in mixed games, plus the predicted margin.
- Release builds of mtg-draft and mtg-play are needed on both machines.

## Nets
- **Labeller:** `fdn-ab3-dense-gae08` i00060 (PC). It labels every scorer game for the whole run.
- **Judge:** `mac-play-dense` i00120, a different net from the labeller. It judges every draft_eval.
- **Pretrained drafter and search's rollout policy:** `mtg/data.nosync/pretrain/fdn-pick`.

## Schedule
| hours | PC | Mac |
|---|---|---|
| 0–1 | sync-code mac, release build, smoke test (`scorer_gen.py ... --hours 0.05`) | release build; search with the 17Lands model, real-games tests at 8 and 32 sims |
| 1–24 | `scorer_gen.py mtg/data.nosync/scorer/gen-a <labeller> --threads 12`; play net trains part-time on the generated decks (below) | search with the 17Lands model at 128 sims; null and leak checks; scorer fits on whatever data has arrived (once the PC is reachable) |
| ~12 | | checkpoint: learning curve; linear refit vs a small neural scorer, all on held-out games |
| 20–32 | search tests with the refit scorer (draft_eval, judge = mac-play-dense i120) | the same, other sims budgets |
| 32–36 | if search wins: one round of training the pick net on search picks, then the real-games test | report |

**Part-time play training (PC, about 4 threads):**
- Continue `fdn-ab3-dense-gae08` as a new run, `--init` from its state, `--gae 0.8 --value-detach --critic-dense 64`.
- `MTG_HUMAN_DECKS` points at a decks file assembled from the generated batches, so it learns to play drafted decks.
- Its i00060 equivalent relabels 2,000 fixed pools at the end (question 3).

## Rules
- Real games are the verdict. Evaluation games never train a scorer.
- The judge is never the labeller.
- Results always show predicted next to real.
- FDN only; the 17Lands held-out split stays untouched.
- Data stays in `mtg/data.nosync`.
- Nothing is pushed.

## Known gaps
- **The Mac can't reach the PC** ("No route to host"). Probably macOS's Local Network permission for this app: System Settings → Privacy & Security → Local Network; the user decides. Until then, scorer data reaches the Mac only if the PC sends it.
- **Search sees other seats' true pools** (determinize keeps them). With `MTG_SEARCH_HIDE_POOLS=1`, those pools come from a shadow draft of fresh packs by the heuristic bot instead (no leak; it also loses the legitimate reads from passed packs, so it errs low).
  - **The final test must include a no-leak arm:** the best search setting, run again with `MTG_SEARCH_HIDE_POOLS=1`, in real games.
  - The leak is accepted while we experiment, and patched before anything ships.
- **The builder's deck in scorer data comes from the 17Lands model's builder.** A refit model builds its own decks when it is used for search. Building with the scorer itself is a later step.
