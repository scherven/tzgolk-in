## 8. What looked wrong

Verified in the code or in the data; the first six affect results or the next run.

1. **c08 depends on the heuristic's score** and loses to the heuristic without it (section 2).
2. **The text encoder dies** in both the play and the draft run (section 7).
3. **`ppo.py --init` loads an FDN net into a DSK run without a warning** (both have 287 ids), with every card's rows on the wrong card.
4. **Two-part names are unknown to the play net.** A card listed as "A // B" is looked up as "A" in play and not found (`vocab.rs:48, 96-100`): 7% of
   the cards in a DSK pack, 14% in WOE, MID and VOW.
5. **Human data still shapes the draft reward.** `scorer_fit.py:104, 149` copies the allowed deck shapes (creatures 10-19, cheap spells 6-15, lands 16-17, ...)
   from the human deck model into every scorer, and the label decks and the drafter started from a net trained on human picks. The rule is
   "human data is a yardstick only".
6. **phase's AI gets stuck on KTK** in 7.2% of its games, always at Taigam's Scheming (section 1).
7. A player's own face-down cards are "unknown" to its net (1.3% of cards seen in DSK and KTK).
8. The bare agent name `phase:hard` drafts like phase but is played by **our** heuristic. Only `phase:hard:play=1:hdraft` plays with phase's own AI. All
   stored baselines used the right name; a new script could easily not.
9. Even a net trained with `--no-ids` can't be loaded for another set.
10. Our own games' card values on DSK agree badly with human win rates (0.10-0.13, against 0.49-0.61 on KTK). Cause unknown.
11. `mtg/SET_COVERAGE.md` is out of date.

