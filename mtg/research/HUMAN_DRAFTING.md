# What strong Limited players think about: draft, build, play

Research notes for turning expert human reasoning into explicit, testable heuristics for the FDN draft/build/play AI. Compiled 2026-12-18 from web sources (links inline). Everything is paraphrased.

**Confidence labels**
- **Consensus**: repeated across many expert sources, or backed by large-sample data.
- **Data**: measured on 17Lands or similar, with the caveats noted.
- **Disputed**: experts or datasets disagree.
- **Opinion**: one author's view, or a single-set observation.

**Read this first: data caveats.** 17Lands numbers come from Arena players who use the tracker, and they average about 55-56% win rate, so they are not 50% baselines. Bo1 games use Arena's hand smoother. The metrics have known biases:
- OH WR (opening-hand win rate) favours cheap cards.
- GIH WR (games-in-hand win rate) favours cards in long-game decks.
- GP WR (win rate when in the deck) mostly measures how good the deck is.
- Win rates of aggressive filler can be inflated by the good decks that play it.

Sources: [17Lands: Using Win Rate Data](https://blog.17lands.com/posts/using-win-rate-data/), [Sam Black, SCG 2021](https://articles.starcitygames.com/2021/03/25/using-17lands-com-as-a-resource-to-improve-at-limited/).

---

## 1. Drafting

### 1.1 Card evaluation frameworks

| Heuristic | Numbers | Confidence | Source |
|---|---|---|---|
| **BREAD** (Bombs > Removal > Evasion > Aggro > Duds/Dregs) is a beginner pick order. It is now widely called outdated: the letters are ill-defined, it ignores format speed, and modern creatures are often better than weak removal (a good 4-drop beats a poor 6-mana removal spell). | none | Consensus that it is a starting point only | [Draftsim BREAD](https://draftsim.com/bread-mtg/), [mtg.wiki](https://mtg.wiki/page/Bread) |
| **Quadrant theory** (Brian Wong, LR): rate a card in four states: developing, parity, ahead, behind. Bombs are good in all four. Cards good only when ahead (pump, auras, aggressive filler) are overrated. Cards that help when behind and at parity carry decks. | none | Consensus as a framework | [Wizards: Quadrant Theory](https://magic.wizards.com/en/news/feature/quadrant-theory-2014-08-20), [Eternal Warcry](https://eternalwarcry.com/articles/d/7teG2XAs8DA/quadrant-theory-part-1-card-evaluation) |
| **CABS** ("Cards that Affect the Board State"): fill the deck with creatures (about 15-18), removal and a few tricks. Avoid durdly non-board cards and prefer consistent cards over boom-or-bust ones. | 15-18 creatures | Consensus-ish (popular alternative to BREAD) | [Draftsim BREAD article, "instead" section](https://draftsim.com/bread-mtg/) |
| **Vanilla test**: compare stats to mana value first, then credit the abilities. | none | Consensus | same |
| You want the best *cohesive pile*, not the best individual cards. A card's value depends on the deck it lands in. Think in roles (blocker vs attacker; "switch hitters" that do both are good early picks). | none | Consensus | [Stoddard, SCG "Thinking Holistically"](https://articles.starcitygames.com/articles/thinking-holistically-about-draft/) |

### 1.2 Pick order by stage, and colour commitment

| Heuristic | Numbers | Confidence | Source |
|---|---|---|---|
| Take the best card (raw power) for roughly the first ~8 picks, then let colour preference grow. | ~P1P1-P1P8 | Consensus (LR ep. 809 framing) | [LR podcast listings](https://podcasts.apple.com/us/podcast/limited-resources/id385051731?l=en-US) |
| Commitment timeline: (1) early pack 1, stay open and follow power; (2) mid/late pack 1, stay flexible because C-level cards are interchangeable; (3) first few picks of pack 2, direction should firm up; (4) mid pack 2, main colour set, still testing the second; (5) late pack 2 to pack 3, pick for curve and synergy. A pack-3 pick-1/2 pivot can still be right. | P2 early = firm up | Consensus on shape; exact timing is opinion | [Drifter, MTGAZone](https://mtgazone.com/limited-spotlight-understanding-signals-and-gaining-the-edge-in-a-balanced-format/) |
| Picks 5-8 of pack 1 are where draft skill shows most: power is flat there, and choices depend on fit and signals. Bots matching human picks are also worst in the middle of the pack (NNetBot only ~40% agreement there). | P5-P8 | Consensus + data | [Stoddard SCG](https://articles.starcitygames.com/articles/thinking-holistically-about-draft/), [Draftsim paper](https://draftsim.com/draftsim-bot-drafting-paper/) |
| Speculate early. Upgrading a weak card to a possible strong card in another colour is worth more than upgrading a C- to a D+ in your colour. Two speculative "gambles" cost only ~5% of a 42-pick draft. | You play only ~55-60% of the cards you draft | Opinion (well argued) | [Mana Club #6](https://manaclub.substack.com/p/mana-club-6-100-thoughts-on-limited-magic) |
| Keep an exit strategy. A speculative pick in a backup colour can beat a replaceable playable in your colours. | none | Consensus | [Saxe, SCG wheel](https://articles.starcitygames.com/articles/understanding-the-wheel-while-drafting/) |
| Top 17Lands players move to the archetypes that are actually strong faster than average players (for example NEO mono-red, SNC Brokers/Azorius) and drop weak ones sooner. | qualitative | Data | [17Lands: Learning from the Best](https://blog.17lands.com/posts/learning-from-the-best/) |
| Simulated pods: if the other drafters stick to their early picks ("easy way"), reading signals ("hard way") does best. If everyone reads signals, holding a colour preference can win. Waiting too long to settle leaves you colourless. | qualitative, small sample | Data (weak) | [17Lands: Simulating Draft Strategies](https://blog.17lands.com/posts/simulating-draft-strategies/) |

### 1.3 Signals and the wheel

| Heuristic | Numbers | Confidence | Source |
|---|---|---|---|
| The strongest signal is a good card arriving late, especially a repeated pattern over several picks. One late card or one pack is not enough, because pack power varies. | P4+ bomb, P6-8 strong common | Consensus | [Drifter](https://mtgazone.com/limited-spotlight-understanding-signals-and-gaining-the-edge-in-a-balanced-format/) |
| The wheel (picks 9-15) is concrete evidence. Every missing card was taken by someone at the table. Count which colours are depleted: if all 4 red cards in a pack are gone, about half the table may be red. | P9-P15 | Consensus | [Saxe, SCG](https://articles.starcitygames.com/articles/understanding-the-wheel-while-drafting/) |
| Plan wheels. If you expect card X to come back, take Y now. You can "soft force" an archetype whose key commons reliably wheel. | none | Consensus | same |
| Signals are noisy: you only control ~20% of each pack's information. Read what comes to you rather than worrying about what you send. | none | Opinion | [Mana Club #6](https://manaclub.substack.com/p/mana-club-6-100-thoughts-on-limited-magic) |
| The colour that is open in pack 1 should also be open in pack 3 (same passing direction). Pack 2 comes from the other side. | none | Consensus (Ben Stark, as cited) | [Eternal Warcry citing Stark](https://eternalwarcry.com/articles/d/jNEbDL9PNzI/it-s-time-to-draft-the-hard-way-in-eternal) |
| **Bots do send signals**, even more readable ones than humans: the pack-1 to pack-3 relationship is steeper on Arena. But bots value cards differently from humans (for example, they overrated white), pick more rigidly (18 rares never passed vs 4 by humans), and don't correct for what is overdrafted. A signal is relative to the bots' ratings. | see source | Data (WAR era) | [17Lands: Do the Bots Send Signals?](https://blog.17lands.com/posts/bot-signals/) |
| Cards that reliably wheel usually have low win rates. Late good cards can be misevaluations that the community quickly corrects. | none | Consensus | [Cardsphere signals guide](https://blog.cardsphere.com/?p=1360) |
| Use ALSA/ATA (when a card is last seen / picked) against GIH WR to find underdrafted cards: high GIH WR but picked late means value. Then check that the win rate isn't carried by good decks (compare drawn vs not-drawn win rate). | none | Consensus + data | [Sam Black SCG](https://articles.starcitygames.com/2021/03/25/using-17lands-com-as-a-resource-to-improve-at-limited/) |

### 1.4 Hate-drafting
- Take a hate pick only when the alternative wouldn't make your deck, mostly in pack 3 once your colours are settled. Sideboard cards count as real value in Bo3. **Confidence:** consensus. **Sources:** [Stoddard SCG](https://articles.starcitygames.com/articles/thinking-holistically-about-draft/), [Upcomer primer](https://upcomer.com/modern-horizons-pre-release-draft-primer/).
- On Arena your opponents aren't from your pod, so hate-drafting has no value there. In our self-play the opponents *are* the pod, so it can matter. **Confidence:** consensus. **Source:** [Draftsim Arena guide](https://draftsim.com/mtg-arena-draft-guide/).
- Ward et al. note that their bots don't model hate-drafting or seat interaction at all. **Confidence:** data paper. **Source:** [arXiv 2009.00655](https://arxiv.org/abs/2009.00655).

### 1.5 Removal vs creatures vs tricks
- Removal is still a top priority, but creatures and two-drops have been revalued upward.
  - Cheap creatures post higher OH WR.
  - Instant-speed removal beats sorcery-speed removal.
  - Sorcery-speed "aura-style" removal is often overrated.

  **Confidence:** data + consensus. **Source:** [Sam Black SCG](https://articles.starcitygames.com/2021/03/25/using-17lands-com-as-a-resource-to-improve-at-limited/).
- Removal has diminishing returns in duplicates in some formats. For example, FDN's Eaten Alive needs a creature to sacrifice, so the 2nd-3rd copy is worse. **Confidence:** opinion (FDN). **Source:** [Draftsim FDN guide](https://draftsim.com/mtg-fdn-draft-guide/).
- Tricks:
  - Play about 2 in a typical deck, with a high creature count so they're castable.
  - Tricks are best on offence against a tapped-out opponent, and bad when blocking into open mana.

  **Confidence:** consensus. **Source:** [Reid Duke, Wizards "Attacking and Blocking"](https://magic.wizards.com/en/news/feature/attacking-and-blocking-2015-07-27).
- Data on decision-heavy cards: the gap between top and average players is largest on cards that need judgement. Examples are Tavern Swindler, Torch Breath and Angelic Observer, at +8 points GIH WR. Top players also cut situational cards more often but win more with them when they play them (Goldhound +8.5 points). So an AI's card ratings should be conditional on deck context, not global. **Confidence:** data. **Source:** [17Lands: Learning from the Best](https://blog.17lands.com/posts/learning-from-the-best/).

### 1.6 Curve during the draft, fixing
- Track your pool against a target. One author's rule is ~5 creatures and ~2 spells per pack; when two cards are close, take the creature. **Confidence:** opinion. **Source:** [Mana Club #6](https://manaclub.substack.com/p/mana-club-6-100-thoughts-on-limited-magic).
- Fill the curve evenly through packs 1-2 and don't stack expensive cards. Late pack 2 and pack 3 picks should fix curve holes (2-drops especially). **Confidence:** consensus. **Sources:** [Stoddard](https://articles.starcitygames.com/articles/thinking-holistically-about-draft/), [Drifter](https://mtgazone.com/limited-spotlight-understanding-signals-and-gaining-the-edge-in-a-balanced-format/).
- Fixing tends to go late, so pick it up when a splash is plausible. Common/uncommon fixing is the fixing you can plan on. **Confidence:** consensus. **Sources:** [Mana Club](https://manaclub.substack.com/p/mana-club-6-100-thoughts-on-limited-magic), [Draftsim splashing](https://draftsim.com/splashing-in-limited-mtg/).

### 1.7 Foundations (FDN) specifics

**FDN 17Lands colour-pair win rates** (Premier Draft, 2024-11-12 to 2025-06-01; read from the [17Lands colour_ratings endpoint](https://www.17lands.com/color_ratings/data?expansion=FDN&event_type=PremierDraft&start_date=2024-11-12&end_date=2025-06-01&combine_splash=true), splashes combined):

| Rank | Pair | Win rate | Games |
|---|---|---|---|
| 1 | RG | 56.0% | 75k |
| 2 | WU | 56.0% | 119k |
| 3 | RW | 55.6% | |
| 4 | BR | 55.2% | |
| 5 | WB | 55.0% | 152k, most played |
| 6 | UB | 54.8% | |
| 7 | GW | 54.4% | |
| 8 | UR | 53.1% | |
| 9 | GU | 52.6% | |
| 10 | BG | 51.9% | |

- Mono-W (+splash) was 59.8% on 10k games.
- Every 3-colour combo was 45-51%.
- **Lesson:** two colours (or near-mono) beats three-colour.

**Expert views:**
- **Format shape:** games run longer than usual, with lots of early 1-for-1 trades from cheap efficient removal: Stab, Burst Lightning, Witness Protection, and the 2-mana W/G removal. Early blockers matter. [Card Kingdom FDN guide](https://blog.cardkingdom.com/the-foundations-draft-guide)
- **Colours:** Black is the most contested. Blue and red are often open but uneven. Don't drift into an "open" lane that lacks removal. [Card Kingdom FDN guide](https://blog.cardkingdom.com/the-foundations-draft-guide)
- **Sweepers:** watch for Day of Judgment and Slagstorm. [Card Kingdom FDN guide](https://blog.cardkingdom.com/the-foundations-draft-guide)
- **Archetypes are "soft":** synergy payoffs (for example Inspiring Call) can be traps. [Draftsim FDN guide](https://draftsim.com/mtg-fdn-draft-guide/)
- **Draftsim colour ranking:** W > R > U > B > G.
- **Draftsim tier 1 archetypes:** WU fliers, RG stompy, UB control.
- **Top commons:**
  - W: Banishing Light, Dazzling Angel, Helpful Hunter, Luminous Rebuke
  - U: Bigfin Bouncer, Refute, Think Twice, Uncharted Voyage
  - B: Bake into a Pie, Stab, Eaten Alive, Infestation Sage
  - R: Burst Lightning, Gorehorn Raider, Courageous Goblin, Sower of Chaos
  - G: Llanowar Elves, Bite Down, Beast-Kin Ranger, Bushwhack
- **Draftsim-specific build rules:**
  - Green-heavy payoffs want 9+ Forests.
  - Raise the Past wants 9+ two-drop creatures.
  - Celestial Armor is worth a splash.

  [Draftsim FDN guide](https://draftsim.com/mtg-fdn-draft-guide/)
- **Card Kingdom archetype view:**
  - Best: WG go-wide aggro.
  - Doubtful: UG landfall/ramp.
  - BR: should play as control.
  - UR: weaker; take Tolarian Terror and Gorehorn Raider over spellslinger payoffs.

  [Card Kingdom](https://blog.cardkingdom.com/the-foundations-draft-guide)

  Note that experts disagree with each other and with the data: Card Kingdom rates GW best, but it is 7th by data.
- **Draft pool vs set:** only about half of FDN's card numbers appear in draft boosters. The guide says cards numbered after #361 are Starter Collection/Beginner Box only. Check our engine's booster card pool against the real booster list. [Card Kingdom](https://blog.cardkingdom.com/the-foundations-draft-guide)

---

## 2. Deckbuilding

### 2.1 Composition and curve

| Heuristic | Numbers | Confidence | Source |
|---|---|---|---|
| Creature count | 15-17 typical. GP top-8 decks: median 16, and over 72% ran 15-18. | Consensus | [Epicstream GP analysis](https://epicstream.com/article/guide-how-to-curve-and-make-the-perfect-magic-the-gathering-draft-deck), [Draftsim](https://draftsim.com/mtg-40-card-deck-number-of-lands/) |
| Creature curve, Verhey (Wizards) | 1-drops 0-2, 2-drops 4-6, 3-drops 3-5, 4-drops 2-4, 5-drops 1-3, 6+ 0-2. When it's close, play the cheaper card, but don't cut a strong expensive card for a weak cheap one. | Consensus | [Verhey, Wizards 2017](https://magic.wizards.com/en/news/feature/how-build-mana-curve-2017-05-18) |
| CFB model curve | 2/7/7/4/3 (1- to 5-drops, all spells) + 17 lands. Others give 2-drops 5-8, 3-drops 5-7, 4-drops 2-6, 5+ at 0-4. Floor of at least five 2-drops and four 3-drops. | Consensus-ish | [search summary of CFB/Epicstream](https://epicstream.com/article/guide-how-to-curve-and-make-the-perfect-magic-the-gathering-draft-deck) |
| Aggro vs control | Aggro tops out at 4-5 mana, has lots of 2-drops and cheap tricks, and no expensive cards. Control can run fewer early creatures if it has early removal. | Consensus | [Verhey](https://magic.wizards.com/en/news/feature/how-build-mana-curve-2017-05-18) |
| Tricks | About 2 tricks in a typical deck | Consensus (Duke) | [Duke, Wizards](https://magic.wizards.com/en/news/feature/attacking-and-blocking-2015-07-27) |
| Don't play a bad card to make a medium card good. A dead card in hand is like a partial mulligan. A single bomb is only 2.5% of the deck, about 17.5% to be in the opening hand. | | Opinion | [Mana Club #6](https://manaclub.substack.com/p/mana-club-6-100-thoughts-on-limited-magic) |
| Curve quality wins "the hidden battle" even without format knowledge. Build two candidate decks and justify every card. | | Opinion | same |

### 2.2 Land count (16 vs 17 vs 18)
- **The old default is 17.** Saxe's rule for breaking it:
  - 16 if the deck functions on 3 lands.
  - 15 if it functions on 2 lands (low-curve aggro).
  - 18 if it wants 6+ lands (ramp, sinks, many 5-6 drops).

  **Confidence:** consensus. **Source:** [Saxe, "Limited Heuristics for Breaking Limited Heuristics"](https://articles.starcitygames.com/articles/limited-heuristics-for-breaking-limited-heuristics/).
- **17Lands data favours 16 lands on average.**
  - About 4M games across 6 sets, 2-colour decks.
  - 16-land decks out-won 17-land decks in ~90% of set×pair subsets, after controlling for curve, rank and card quality.
  - Example: LTR BR was 59.5% vs 58.3%.
  - Proposed mechanism: about one extra spell, giving +0.33 mana spent per game.
  - Caveats: selection bias (better players tweak land counts), and the Bo1 hand smoother reduces screw/flood. Bo3 shows a similar trend.

  **Confidence:** data, disputed interpretation. **Sources:** [jackjosephwright analysis](https://jackjosephwright.github.io/mtg_16_17_land_website), [r/lrcast weighted-sampling analysis](https://libreddit.winscloud.net/r/lrcast/comments/1fye8ow/16_is_the_new_17_mathematical_analysis_of_17lands).
- **Simulation (teryror, Karsten-style).** Probability of having lands on curve with 17 lands:
  - 3rd land on turn 3: ~90%
  - 4th land on turn 4: ~76%
  - 5th land on turn 5: ~59%

  With 16 lands those are ~87% / 71% / 52%. Recommended counts:
  - Low curve (keeps 2-3 landers): 15
  - Midrange: 17-18
  - High curve: 18

  **Confidence:** math. **Source:** [teryror gist](https://gist.github.com/teryror/881d60e08480a56043895d3bbb83c374).
- Mana creatures (Llanowar Elves) and cheap card draw count partially toward the land count. Rebuild the mana base around them. **Confidence:** consensus. **Source:** [Mana Club](https://manaclub.substack.com/p/mana-club-6-100-thoughts-on-limited-magic).

### 2.3 Colour sources (Karsten)
Karsten's 2022 tables (target ~90% to cast on curve, 40-card column, assuming 17 lands):

| Cost | Sources needed |
|---|---|
| 1-drop C | 9 |
| 2-drop 1C | 9 |
| 2-drop CC | 14 |
| 3-drop 2C | 8 |
| 3-drop 1CC | 12 |

The teryror recomputation (17 lands, on curve) gives similar numbers: C=10, 1C=9, CC=14, 2C=8, 1CC=13, CCC=16, 3C=7, 2CC=11.

**Practical consequences:**
- A 9/8 split covers single-pip cards in both colours. CC 2-drops and 1CC 3-drops want your main colour at 12-14 sources.
- So heavy-pip early cards push you toward a lopsided or near-mono base. FDN mono-W's 59.8% fits this.
- Never run fewer than 8 sources of a main colour.

**Confidence:** consensus (maths). **Sources:** [Moxgate reproduction of Karsten 2022](https://www.moxgate.com/guides/play-better/color-sources/), [scrollvault](https://scrollvault.net/guides/mana-bases.html), [teryror gist](https://gist.github.com/teryror/881d60e08480a56043895d3bbb83c374), [original TCGplayer article](https://www.tcgplayer.com/content/article/How-Many-Sources-Do-You-Need-to-Consistently-Cast-Your-Spells-A-2022-Update/dc23a7d2-0a16-4c0b-ad36-586fcca03ad8/) (not readable by fetch).

### 2.4 Splashing

**How many sources:**
- About 3 sources for 1 splash card.
- 4-5 sources for 2 splash cards.
- Two splash cards is about the limit; a 3rd makes it a 3-colour deck.

**What qualifies:**
- Splash only bombs and premium removal with one off-colour pip that aren't needed early.
- Never splash early drops, CC cards, or synergy-dependent cards.

**When to splash:**
- Slow, grindy decks and Sealed: yes.
- Aggro: generally no.

**Breaking the 3-source rule (Saxe):**
- Need more sources: the card is best early.
- Need fewer: the deck has lots of card selection, or the card is castable without the splash colour.

**Data:**
- FDN 3-colour decks posted 45-51% against 52-56% for 2-colour.
- 17Lands' manabase evaluator shows splashes without fixers are poor, and each fixer (dual, Evolving Wilds) adds measurable castability.

**Confidence:** consensus + data. **Sources:** [Draftsim splashing](https://draftsim.com/splashing-in-limited-mtg/), [Saxe SCG](https://articles.starcitygames.com/articles/limited-heuristics-for-breaking-limited-heuristics/), [17Lands manabase evaluator](https://blog.17lands.com/posts/manabase-evaluator/), FDN colour data above.

### 2.5 Play vs draw
- Default: choose to play.
- Choose draw when:
  - you have dense cheap removal, or
  - both decks are slow, late-game decks.

  If the opponent chose draw, consider mirroring them. **Confidence:** consensus. **Source:** [Saxe SCG](https://articles.starcitygames.com/articles/limited-heuristics-for-breaking-limited-heuristics/).
- Typical Arena play/draw gap is ~3 points (51.5/48.5 normalised). It is bigger in fast formats (~6 points in HBG). Only very slow formats (RNA, THB) favoured the draw. **Confidence:** data. **Source:** [MTGAZone](https://mtgazone.com/first-look-at-alchemy-horizons-baldurs-gate-draft-data/).
- After the London mulligan, a 7-card hand on the play won 59.4% vs 56.8% on the draw (Bo3, 17Lands). **Confidence:** data. **Source:** [17Lands: London Mulligan](https://blog.17lands.com/posts/london-mulligan/).

---

## 3. In-game

### 3.1 Mulligans
- **Cost of a mulligan** (17Lands Bo3, London mulligan, 23.7k games):

  | Hand | On the play | On the draw |
  |---|---|---|
  | 7 | 59.4% | 56.8% |
  | 6 | 46.3% | 44.9% |
  | 5 | 35.9% | 28.3% |

  The first mulligan costs about 12 points. About 79% of hands are kept. **Confidence:** data. **Source:** [17Lands](https://blog.17lands.com/posts/london-mulligan/).
- **Land-count keep rules, on the draw, 17 lands** (Nelson, SCG, simulation):

  | Hand size | Keep | Close calls |
  |---|---|---|
  | 7 | 3-5 lands | 2 lands |
  | 6 | 2-5 lands | 2 and 5 lands |
  | 5 | 2-4 lands | |
  | 4 | anything | |

  Never go to 3. **Confidence:** math. **Source:** [Nelson, "Limiting Chance: Optimal Mulligans"](https://articles.starcitygames.com/articles/limiting-chance-optimal-mulligans/).
- **2-landers on 7 cards are borderline.**
  - Keep more readily on the draw, with cheap spells, or when the opponent already mulliganed.
  - Low-curve 16-land decks should keep 2-3 landers.

  **Confidence:** consensus. **Sources:** [Wizards mulligans](https://magic.wizards.com/en/news/feature/mulligans-part-ii-limited-2015-06-15), [teryror](https://gist.github.com/teryror/881d60e08480a56043895d3bbb83c374).

### 3.2 Attacking, blocking, tricks (Reid Duke)

**Attacking:**
- Be bold. Passivity is as bad as recklessness, and creatures that never attack waste value.
- Attack when the boards are similar and you are the aggressor.
- Make trades sooner rather than later, which gives fewer windows for tricks or removal. The exception is when you need the creature for a planned turn.
- Pure bluff attacks (a small creature into a big one) are rare: use them in close races. Semi-bluffs are good: attack when you'd prefer no block but can live with one.

**Blocking:**
- Usually block an equal attacker to trade, so you don't fall behind in the race.
- Generally block with defensive creatures.
- If an unknown opponent attacks a smaller creature into your bigger one, they often have a trick, so not blocking is often right.

**Tricks:**
- Don't plan to use tricks while blocking, because the opponent has all their mana up.
- Don't cast tricks into open mana (risk of a 2-for-1).
- A trick held as a fallback is fine: cast your main spell now, or hold the trick if they block.
- The non-active player acts last with full information.

**Confidence:** consensus. **Source:** [Duke, Wizards 2015](https://magic.wizards.com/en/news/feature/attacking-and-blocking-2015-07-27).

### 3.3 Playing around specific cards (format knowledge)
- **Build a shortlist** of the opponent's likely instants from their colours and archetype, and from the format's trick/removal list.
  - If they didn't use a card when it would obviously have been good, that card becomes less likely.
  - Holding specific mana open (for example 2 blue) points to specific cards.
  - A quick pass after drawing suggests a blank or an uncastable card.
  - Refusing an even trade at a healthy life total suggests a trick.
  - Attacking alone into a possible double block suggests a pump spell.

  **Confidence:** consensus (in effect Bayesian). **Source:** [Reflecting Ruel, "Deducing Your Opponent's Hand"](https://articles.starcitygames.com/articles/reflecting-ruel-deducing-your-opponents-hand-in-zendikar-limited/).
- **Levels of thinking** (Level 1 → higher):
  - Level 1: a beginner plays around "some trick".
  - Higher levels: a stronger player plays around the specific tricks that exist in the format, weighted by how likely they are and how much it costs to play around them.

  **Confidence:** consensus. **Source:** [MTGGoldfish "Magic Empathy"](https://www.mtggoldfish.com/articles/magic-empathy) (search snippet only; page refused fetch).
- **Track the opponent's instants and key cards across games of a match**, and note them down. In FDN, expect Day of Judgment / Slagstorm, and play around a sweeper by not overextending when ahead. **Confidence:** consensus. **Sources:** [CoolStuffInc note-taking](https://www.coolstuffinc.com/a/aemarling-021215-foolproof-magic-3), [Card Kingdom FDN](https://blog.cardkingdom.com/the-foundations-draft-guide).

### 3.4 Removal timing (Duke's four questions)

1. **Can they save it?** Could the opponent save the creature at instant speed, and how bad would that be?
2. **Extra value:** can you catch an aura or trick, or a double block, for a 2-for-1?
3. **Convenience:** is the mana efficient now, and do you need next turn's mana?
4. **Making them uncomfortable:** does holding mana open make their decisions awkward?

Rules of thumb:
- If you must kill an attacker before it deals damage, do it in your own main phase.
- Bait a trick by blocking, then respond with removal.
- Use cheap removal on early threats freely, but save premium removal for the threats that matter (Sperling).
- On a stalled board, hold removal for a game-swinging moment.

**Confidence:** consensus. **Sources:** [Duke, SCG Theros](https://articles.starcitygames.com/articles/timing-your-removal-spells-theros-limited/), [Sperling, "Save That Removal Spell"](https://articles.starcitygames.com/articles/save-that-removal-spell/).

### 3.5 Who's the beatdown, racing, clocks
- **Define the clock** as the turns each side needs to kill the other if the board stays as it is. Compare the two clocks every turn. **Confidence:** consensus. **Sources:** [Wizards damage racing](https://magic.wizards.com/en/news/feature/damage-racing-2015-05-04), [TopTierTactics](https://www.toptiertactics.com/2012/01/putting-your-life-on-a-clock-in-magic-the-gathering/).
- **If you're being attacked, you're usually behind.** Stabilise with blocks and removal before racing, then "turn the corner" once you have stabilised. **Confidence:** consensus. **Source:** [Wizards damage racing](https://magic.wizards.com/en/news/feature/damage-racing-2015-05-04).
- **Life is worth more when low**, and more against burn/reach decks. Spend life to buy tempo. **Confidence:** consensus. **Source:** same.
- **Chump-block late**, not early, but not so late that reach, evasion or a trick kills you. **Confidence:** consensus. **Source:** same.
- **Answer threats according to the opponent's clock:** if it is fast, survive first and chase value later. **Confidence:** opinion. **Source:** [Mana Club](https://manaclub.substack.com/p/mana-club-6-100-thoughts-on-limited-magic).
- **"Who's the beatdown"** (Flores): in each matchup, decide whether you are the aggressor or the controller. Usually the slower or less powerful late-game deck should be the aggressor. **Confidence:** consensus; the classic article was not retrievable, so this is a summary from general knowledge.

### 3.6 Playing to outs, ahead vs behind

**When behind:**
- List your outs and play as if you will draw one.
- Take risks. Variance is your friend when you are losing.
- Complicate the board.
- Give the opponent chances to make mistakes.

**When ahead:**
- Ask what they need to win, and close those doors.
- Hold back resources against a sweeper or burn.
- Simplify by trading.
- Reduce variance.

**Confidence:** consensus. **Source:** [Wizards "Playing Ahead, Playing Behind"](https://magic.wizards.com/en/news/feature/playing-ahead-playing-behind-2015-03-30).

### 3.7 Sequencing / mana use
- **Default:** use all your mana every turn (curve out). **Confidence:** consensus. **Source:** [Saxe SCG](https://articles.starcitygames.com/articles/limited-heuristics-for-breaking-limited-heuristics/).
- **Break the default when:**
  - a threat needs an immediate answer, or
  - holding mana creates awkwardness for the opponent, or
  - a cheaper card is much stronger on the current board.

  **Confidence:** consensus. **Source:** same.
- **Play spells you don't need precombat in the second main phase.** This keeps information and trick threats hidden, and dodges reactive cards. **Confidence:** consensus. **Source:** [Reflecting Ruel](https://articles.starcitygames.com/articles/reflecting-ruel-deducing-your-opponents-hand-in-zendikar-limited/).

---

## 4. Where bots / AIs fall short

- **Pick-imitation bots**:
  - Ward et al. tested five bots on 100k+ Draftsim human drafts: random, raredraft, DraftsimBot (heuristic: card rating + colour fit, with speculate-then-commit phases), BayesBot and NNetBot. The neural net matched humans best, but only ~40% in mid-pack, where synergy and pool fit decide picks.
  - These bots imitate humans rather than optimise win rate.
  - They ignore hate-drafting and seat interaction.

  **Confidence:** data. **Sources:** [arXiv 2009.00655](https://arxiv.org/abs/2009.00655), [Draftsim summary](https://draftsim.com/draftsim-bot-drafting-paper/).
- **Arena bots**:
  - They follow rigid ratings with little variance and never adjust for gaps in their pool.
  - Their mis-valuations persist, because bot pods don't self-correct like human metagames.
  - This makes them predictable and exploitable: humans learn which cards wheel and draft the archetypes bots undervalue.

  **Confidence:** data + opinion. **Sources:** [17Lands bot-signals](https://blog.17lands.com/posts/bot-signals/), [Zvi, LessWrong](https://www.lesswrong.com/posts/mLzA746mERFsZEq8j/magic-arena-bot-drafting).
- **Forge game AI**:
  - It is rule-based and evaluates attacks and blocks one creature at a time, so it misplays multi-creature combat.
  - It is fooled by keywords (deathtouch, first strike style effects), fires tricks at bad times, and makes poor double blocks and chumps.
  - Its own wiki says it is best with aggro/midrange.

  **Confidence:** anecdotal, older. **Sources:** [Forge wiki AI](https://github.com/Card-Forge/forge/wiki/ai), [mtgrares blog](https://mtgrares.blogspot.com/2010/05/forges-awesome-ai.html?m=0), [slightlymagic threads](https://www.slightlymagic.net/forum/viewtopic.php?p=183918).
- **Where the human edge is largest** (17Lands top vs average players):
  - decision-heavy cards
  - situational cards, played only in the right deck
  - adapting archetype choice to what is actually winning

  These are exactly the deck-context and game-context judgements a static rating can't capture. **Confidence:** data. **Source:** [17Lands Learning from the Best](https://blog.17lands.com/posts/learning-from-the-best/).
- **Deck-strength prediction** is a newer research direction. Rigaux & Kashima (2026) predict a drafted deck's outcome from the pick sequence. They note that earlier work only predicted picks and never modelled what the deck would win. This supports drafting toward "expected deck win rate" rather than "pick what humans pick". **Confidence:** research. **Source:** [arXiv 2607.04782](https://arxiv.org/abs/2607.04782).
- **Data metrics carry biases** that a bot trained on them inherits:
  - GIH WR favours long-game cards.
  - OH WR favours cheap cards.
  - Aggro filler is inflated by good decks.
  - Gold cards look strong because they only make it into their own archetype.

  Use drawn-vs-not-drawn (IWD) and archetype-conditional rates. **Confidence:** consensus. **Sources:** [17Lands](https://blog.17lands.com/posts/using-win-rate-data/), [Sam Black](https://articles.starcitygames.com/2021/03/25/using-17lands-com-as-a-resource-to-improve-at-limited/).

---

## 5. The heuristics most likely to move an AI's win rate (my ranking)

1. **Two colours, near-mono when possible; no 3-colour decks without real fixing.** In FDN, 3-colour decks win 45-51% vs 52-56% for 2-colour, and mono-W (+splash) wins 59.8%. This is the biggest easy gap in the data.
2. **Karsten source counts as a hard build constraint.** Main colour ≥8 sources; CC 2-drops / 1CC 3-drops need 12-14 sources; splash = 3 sources per card, at most 2 splash cards. Uncastable spells are the commonest silent loss.
3. **Land count by curve, with 16 as the default.** Use 15-16 for low curves and 17-18 only for high curves/sinks, and count Elves/card draw as part-lands. The data shows ~1 point for 16 over 17 on average.
4. **Curve and creature quotas** (15-17 creatures, 5+ two-drops, ≤4-5 cards at 5+), enforced during the draft as well as at build time. Curve quality is the "hidden battle", and pick-time quotas stop late-pack holes.
5. **Removal timing per Duke's four questions**: cheap removal on tempo threats, premium removal saved for real threats, cast in your own main phase against attackers. Misspent removal is a large, frequent EV leak.
6. **Format-aware trick modelling.** Infer the opponent's possible instants from their colours, untapped mana and the known FDN trick/removal list, then update on their behaviour (refused trades, held mana). This turns "play around everything" into weighed risk.
7. **Clock comparison each turn (beatdown vs control role).** Race only when your clock is ≤ theirs. Otherwise stabilise first, then turn the corner. This settles most attack/hold decisions.
8. **Ahead → simplify and play around their outs; behind → maximise variance and play to your outs.** Switching risk appetite by position is cheap to implement and fixes systematic late-game losses.
9. **Combat: attack boldly when trades are fine, trade early, block equal attackers, don't block into open mana with a trick plan.** Forge-style AIs lose most in multi-creature combat, and these rules are where human play differs.
10. **Mulligan by land count and curve** (7 cards: keep 3-5 lands, 2 only with cheap spells / on the draw; never below 5). A mulligan costs ~12 points, so both over- and under-keeping are expensive.
11. **Deck-context card values, not global ratings.** Situational cards gain +6-8 points of GIH WR in the right deck, which is where top players beat average ones.
12. **Draft structure: take raw power for ~8 picks, firm up early in pack 2, fill curve and fixing late.** Matches expert consensus and the 17Lands simulations, and avoids both force-drafting and colourless drifting.
13. **Signal reading from late good cards and the wheel, relative to the passers' own ratings.** In self-play the other seats are bots with known ratings, so "open" can be computed exactly. This is the MTG_SEARCH_OPP=profile idea.
14. **Splash only off-colour, single-pip, non-early bombs or removal.** It avoids the 3-colour trap while keeping the upside.
15. **Choose play by default; choose draw only with slow, removal-heavy decks against slow opponents.** It is worth ~3 points per game in normal formats.

### Suggested experiments (each heuristic → an A/B in our harness)
- Builder ablations:
  - land count 16 vs 17 vs curve-based
  - Karsten source constraint on vs off
  - splash allowed vs forbidden vs gated by Karsten
  - creature/curve quotas on vs off
- Drafter ablations:
  - curve/creature quota term in pick score
  - commit timing: P1P5 vs P1P8 vs P2P1
  - exact "openness" signal from neighbour ratings
  - hate-pick in pack 3 when the pick margin is below ε
- Player ablations:
  - Duke removal-timing rules
  - format-trick inference (prior from the FDN instant list × untapped mana, updated on refused trades)
  - clock-based role selection
  - variance-seeking when behind
  - mulligan thresholds
- Measure each against the current baseline in mirrored decks (same 40 cards on both sides) to isolate play skill from deck quality.
