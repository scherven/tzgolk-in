# Rewards: from a pick to a game action

The hard part of draft-and-play is credit. A seat makes about 45 picks, one build, and a few hundred game decisions. At the end there is one record, such as 2-1. This document defines what each decision is trained on, and why the result stays learnable.

Rules carried over from `TRAINING_LESSONS.md`:
- each value head is trained on exactly one quantity, with no blends;
- MTG has no score, so the outcome is win or loss;
- life, cards and board are auxiliary heads only.

## 1. The chain

```
picks p1..p45 ──► pool P ──► build B(P) = deck D ──► matches vs the field ──► games g ──► actions a
     draft value        deck value S(D)          match result           game result    play value
```

Each link has its own value function:

| Level | Value function | Meaning | Trained on |
|---|---|---|---|
| Game | `V_play(s)` | P(this seat wins this game \| state) | game results |
| Deck | `S(D)` | the deck's strength: its win probability against the reference field, under the current play policy | many games per deck (§3) |
| Pool | `S*(P) = max_B S(B(P))` | the best deck the pool can make | build search plus `S` |
| Draft | `V_draft(o_t)` | expected `S*` of the final pool, given this point in the draft | the draft's final `S*` |

**Throughline.** Each level's terminal target is the next level's value. Draft's target is `S*`, build's is `S`, and a game's is the win.

The raw event record (2-1) is never the direct target for picks. It is a 3-sample estimate of `S`, contaminated by the opponents' decks and play. It is still recorded, used for evaluation, and folded into `S` as data.

## 2. Game decisions: win/loss, with a deck-aware baseline

- **Terminal reward:** +1 for a win, −1 for a loss, 0 for a draw or a game stopped by the cap. γ = 1.
- **GAE** over the seat's decisions, with λ ≈ 0.95.
  - Trivial decisions are auto-passed, so they are not in the trajectory.
  - Mulligans are decisions in the trajectory.
- **The baseline must know both decks.**
  - `V_play` at game start must already predict P(win) from the two decklists and play/draw.
  - Otherwise a strong deck's wins look like good play. The policy then learns "be in a good deck", and play decisions get credit that belongs to the draft.
  - So `V_play`'s input includes a deck summary of both decks. For the opponent's deck, only the critic sees it (§6).
  - Check this with an audit: mean advantage at game start ≈ 0, per deck pairing.
- **Best of three.** Each game is its own episode with its own win/loss. Match play adds no extra reward: winning games is what wins matches. Sideboarding, if added, is scored by the match result.

## 3. Deck strength `S(D)`: the bridge

`S` turns noisy, opponent-dependent results into a stable number per deck.

**Model.** A Bradley–Terry style matchup model over decks:

```
P(D_a beats D_b | on the play/draw) = σ( s(D_a) − s(D_b) + m(D_a, D_b) + δ_play )
```

- `s(D)`: a net over the deck's card multiset. It is a set encoder with per-card embeddings shared with the other nets.
- `m(D_a, D_b)`: a small, antisymmetric matchup term, for example aggro beats control.
- `δ_play`: the play/draw advantage.
- `S(D) = E over D_b in the reference field of P(D beats D_b)`. The **reference field** is a rolling sample of decks from recent rooms, so `S` tracks the current metagame.

**Training data.** Every game ever played, labelled by winner. Games come from:
- (a) normal room matches;
- (b) **deck ladders**: extra games of a finished deck against random field decks, with the current play policy on both sides. This is cheap and needs no new draft. It gives each deck tens of games instead of 3.

**Why not just count wins per deck?** Each deck is built once, and 3 to 10 games is too few. The model pools what it learns across decks through shared card embeddings, and that sharing is what makes the estimate usable.

**Policy drift.** `S` is measured under the current play policy. When play improves, `S` is refit on a recent window, which is the same windowing used for replay. Deck-ladder games carry the play-net generation id.

## 4. The build decision

- **Action:** choose 23 spells from the pool, plus a basic-land split, with fixing included.
  - Begin as a scored set: a policy over "include card i" plus a land head. Or search with `S` as the evaluator: start from a greedy build and do local swaps that raise `S`.
- **Reward:** `S(D)` of the submitted deck. It is not the event record, which is noise plus the opponents.
- **The baseline is the pool's value.** Advantage = `S(D) − S*_est(P)`. That measures the builder's skill, not the pool's quality.
- **Counterfactual builds** are free: score K alternative builds of the same pool with `S` and train the builder toward the best. This is the build-level version of search-improved targets.
- Check: `S` must be trustworthy on builds the builder would never choose. Hold out deck-ladder games of perturbed builds (one card swapped) and test `S`'s ranking on them.

## 5. Each pick

A pick changes the pool, which changes `S*` at the end. The pick's credit is its effect on the final deck:

- **Return:** `G = S*(P_final)`, given to every pick of the draft. It is a terminal reward with γ = 1.
- **Advantage** from `V_draft` by TD / GAE: `A_t = V_draft(o_{t+1}) − V_draft(o_t)` (λ-mixed with `G`).
  - `V_draft` sees the pool, the pick number and seat memory.
  - The critic version also sees hidden information: other seats' pools and the unopened packs (§6).
- **Pick-time shaping** comes from the deck model: `Φ(P) = S*_est(P_partial)`, the best deck the pool could make if the draft ended with free filler.
  - The potential-based shaping `F = Φ(P_{t+1}) − Φ(P_t)` keeps the optimal policy unchanged (Ng et al. 1999).
  - It gives each pick a dense signal from the first iteration.
  - It is essentially a learned "how much did this card improve my deck" rating, made consistent across the draft by the terminal `S*`.
- **What it captures:**
  - A card's raw power, through `Φ`.
  - Fit with the pool, because `S*` is a deck-level value.
  - Signals and wheeling, because `V_draft` sees which cards were taken from packs we saw. Reading that an open color makes future picks better raises `V_draft`.
  - Hate-drafting comes only through what it changes for us. Taking a card denies a neighbour, and `S` is measured against the field. Our draft reward ignores the neighbour's deck, so hate-drafting is under-valued by design. That is a real limitation, and small in an 8-seat pod.
- **Variance per draft:** one number per 45 picks. Plan on thousands of drafts per checkpoint, with the shaping doing most of the early work. Paired rooms (same seed, one controller changed) are the clean A/B test.

## 6. Hidden information in values

| Value | Actor's view | Critic's view (training only) |
|---|---|---|
| `V_play` | `filter_state_for_viewer`, plus our deck, plus what we have seen of theirs | the full state, including both decklists |
| `S`, `S*` | not used by an actor | public: it is a function of decks only |
| `V_draft` | pack, pool, seat memory | plus all pools and unopened packs |
| builder | own pool | — |

The asymmetric critic lowers variance without letting the policy cheat. The actor's net never reads critic-only inputs. The contract test in `DRAFT_ROOM.md` §3 enforces this.

## 7. Diagnostics from the chain

Each room writes the full chain: pick → in the deck? → drawn in a game? → game result. That gives, per card:

- **GIH WR**, win rate when in the opening hand or drawn (17Lands-style), from our games;
- **pick rate and ALSA** (average last seen at), per learned drafter;
- **`ΔS` when the card is added to a random pool**, the model's view of the card.

When these disagree, that is the alarm: a card with a high GIH WR that the drafter passes means the draft value is wrong, and the reverse means the play policy can't use the card. The per-card table is also the interpretability layer, and the fixed-rating bot is built from it.

## 8. Order of training (matches DESIGN.md §2.4)

1. **Play.** `V_play` and policy on a fixed library of heuristic-drafted decks, with the deck-aware baseline from day one.
2. **`S`.** Fit it on those games plus deck ladders. Check it against held-out games: calibration, and ranking of perturbed builds.
3. **Build.** Trained against `S`.
4. **Draft.** Trained against `S*`, with `Φ` shaping.
5. **Alternate.**
   - Refresh the deck library from the new drafters, then retrain play.
   - Refit `S` on the recent window, then the builder, then the drafter.
   - Each component is gated on paired-seed results against its previous version.

Cubes and sets differ only in the card pool and how packs are made. Every value here is defined over card multisets and game states. The per-card embeddings later become functions of card text (DESIGN.md §2.5), and nothing in the reward chain changes.
