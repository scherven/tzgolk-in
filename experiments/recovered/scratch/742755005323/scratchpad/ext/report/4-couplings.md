## 4. What is tied to one set

Line numbers are for commit 861abe9. Effort: S = under 2 hours, M = up to a day, L = several days.

### Stops a new set, or breaks it silently

| Where | What is tied | What happens on a new set | Fix, effort |
|---|---|---|---|
| `selfplay/src/nn.rs:380-394, 421, 467` | a net file names its set and has one row per card id | refused: "a net for mtg-play:set:FDN, this build is …" | done: `mtg/tools/net_to_set.py` carries a net by card name |
| `selfplay/train/ppo.py:363, 629, 678` (`--init`) | the sizes are checked, the set's name is not | **FDN and DSK both have 287 ids, so an FDN net loads into a DSK run without a word, with every card's rows on the wrong card** (checked). KTK is refused by size | S: compare the name, then carry |
| `mtg/room/src/vocab.rs:48, 96-100` | a card listed as "A // B" is looked up by the name in play, "A" | **the play net sees an unknown card.** 23 DSK cards (all its Rooms), 7% of the cards in a DSK pack; 14% in WOE, MID and VOW; 830 cards in 60 of the 179 sets; none in FDN | S: index both face names |
| `mtg/ai/src/play.rs:298-313` | only 8 kinds of action name their card | turning a face-down creature up, opening a Room, crewing: the net isn't told which card (section 1) | S |
| `mtg/ai/src/ctx.rs:40-42, 82` | one set per process | no batches from several sets | done outside Rust: `mtg/tools/multi_set.py` runs one process per set |
| `mtg/tools/bridge.py:174-175, 292`, `scorer_gen.py:79-87`, `scorer_fit.py:104`, `draft_eval.py:38-49`, `bridge_final.py:66, 121`, `phase0.py:53, 131`, `ablate.py:75`, `draft_ab.py:14-55`, `draft_real_games.py:24-25` | `set:FDN` and `fdn-*` files are written into the scripts | they run FDN whatever you ask for | M: one `--set` option and one rule for paths |
| `selfplay/tools/trainctl.py:748, 790` | falls back to FDN when a run has no `MTG_FORMAT` | the dashboard shows FDN card data for another set | S: fail instead |
| `mtg/tools/scorer_fit.py:104, 149` | the allowed deck shapes ("support") are copied from the human deck model | crashes without a 17Lands file. **It also means human data shapes the draft reward today** (`deck_model.rs:33`: 0.1 logit per card outside) | S: limits from our own decks, or fixed ones |
| `mtg/tools/scorer_gen.py:80` | label decks come from `fdn-pick`, the net trained on human picks | no such net for other sets | S: the current drafter, or the heuristic |
| `mtg/ai/src/play.rs:167`, `selfplay/src/game.rs:183-192`, `records.rs:12` | action ids are 16-bit | they wrap around without an error above 8,183 cards in one list (all 179 sets have 29,688) | M. Not needed below about 28 sets |

### Runs on any set, but plays or drafts worse

| Where | What is tied | Effect | Fix, effort |
|---|---|---|---|
| `mtg/ai/src/deck_model.rs:271`, `mtg/room/src/heuristic.rs:187-212, 221-276` | at most two colours | no three-colour or splash decks: hurts KTK, gold sets and cubes | M |
| `heuristic.rs:221-276`, `mtg/ai/src/build.rs:56` | the heuristic builder and the build net's land phase use basic lands only | dual lands per heuristic deck: 0.00 in FDN and DSK, 0.03 in KTK (8,000 decks each). The scorer's own builder does use them | M |
| `mtg/ai/src/play.rs:200-207, 330` | untapped mana by colour counts basic land types only | a dual land looks colourless to the net | S |
| `play.rs:71, 74`, `vocab.rs:19-24` | 8 creature keywords, 14 card keywords, 12 creatures a side in the dense view | new mechanics reach the net only through the card's rules text | M, per set |
| `play.rs:430-470` | a face-down card has no name | a player's own morph or manifested card is "unknown" to its owner too (1.3% of cards seen in DSK and KTK) | S |
| `play.rs:398` | the kind of decision is hashed into 32 inputs | 15 inputs are shared among the 45 kinds we met. The worst pair is surveil and discard: choosing a card means "keep it" in one and "throw it away" in the other (67 and 42 per 100 FDN games) | S |
| `heuristic.rs:147-172, 298` | hand-written card values and play rules | they run on every set, and the nets read them (action byte 66, see Test K). On FDN the card values reach a correlation of 0.31 with human win rates (HEURISTIC_REPORT); other sets weren't measured | leave |
| `deck_model.rs:92, 188` | the scorer weighs cards by name; an unknown card counts 0 | needs a refit per set | see section 6 |
| `mtg/ai/src/ctx.rs:58-77` | the set's own row in the card table | **dead in c08:** no unit of the text encoder reacts to it, so it can't tell sets apart | give it to runs on several sets only |

### Fixed by design, no obstacle for sets or cubes

40-card decks (`format.rs:240`, `cli.rs:244`, `build.rs:210`, `deck_model.rs:28-30`), three packs (`format.rs:140, 191`), pods of 8
(`draft.rs:119`), two players per game (`play.rs:262, 948`), basics without Wastes (`vocab.rs:16`). Constructed formats or
multiplayer would need all of these.

Already free of any set: the rules-text table (one append-only list of 5,086 tokens from phase's whole card database), the dense
observation, the action features, the positional actions, the critic of the bridge run (it reads no card ids), the room, the runner
and the trainer.

