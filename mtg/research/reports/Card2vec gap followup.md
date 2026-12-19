# Card2vec prior work: gap follow-up

This fills three gaps in "Card2vec encoder prior work", from the full papers. Detailed notes are in `research_notes/Card2vec gap followup/gaps.md`.

## DraftFM: strong held-out numbers, no representation ablation

DraftFM represents each card with 775 frozen numbers ([arXiv 2608.19568](https://arxiv.org/pdf/2608.19568)). 391 of them are hand-built structured features: mana value and cost, colors, types, 128 creature-subtype slots, 166 keyword slots, power/toughness/loyalty, rarity, layout, and 26 "rules-text shape" values (text length, line count and flags for common patterns). The other 384 come from the frozen pretrained sentence encoder bge-small-en-v1.5, run over the type line and rules text with the card's name removed and reminder text kept. A shared 775→512→256 MLP embeds each card. Four-query cross-attention summarises the pool, and an MLP scores each pack card against pool and context. The model has 1.64M parameters and no card or set IDs.

It trains on 149.5M 17Lands human picks from 29 sets. BRO, FDN and MSH are withheld from both the picks and the feature vocabularies. Top-1 agreement is **50.8% on BRO, 60.4% on FDN and 56.7% on MSH**, against 68.6% in-distribution. The 95% intervals are under ±0.1 point.

Four details matter for us:

- **The three held-out sets chose the model width, so they are development sets, not a test set.** The author says the numbers "read optimistic".
- **Reprints stay in.** The paper says a held-out set includes "some ordinary reprints, mostly staples and basic lands". It argues they confer no advantage because the model has no card identity. It never counts them or reports a reprint-free number. A reprint still carries exactly the feature vector the model was fitted on, so this is untested.
- **There is no ablation of the representation.** Text versus no text, features versus no features, and encoder choice are all untested. Width barely matters (0.21 points across d=128–512). Set-to-set differences are about 10 points. In-distribution validation ranked the widths differently from the held-out sets.
- **There is no per-card-type failure analysis.** The paper reports only that expert first picks are hardest (−2.8 to −5.3 normalised points) and that the model is overconfident everywhere.

DraftFM uses human data and a pretrained language model, so it belongs only in the contrast arm.

## Cardsformer and its AAMAS successor

**Cardsformer** ([ECAI 2023](https://ebooks.iospress.nl/doi/10.3233/FAIA230581), [code](https://github.com/WannianXia/Cardsformer)) represents each game entity as numeric stats plus a **pretrained MPNet sentence embedding** of its text, projected to 64+256 dimensions. Both of its networks are 4-layer, 8-head Transformers.

- **Prediction Model.** It predicts the next-step numeric values of hero and minion entities given state and action. The loss is squared error divided by the number of values that actually changed. A key trick: card stats are **randomised at the start of every episode**, so the model cannot use them as an ID and has to read the description.
- **Training data.** The trajectories come from **random actions, not human games**: 10,000 games and about 800k pairs, from 20 decks whose cards use 186 distinct descriptions.
- **Policy.** It is trained by self-play Deep Monte-Carlo for 100M frames, which took about 11 hours on 8 Titan XP GPUs.
- **Unseen cards.** Test decks swap in 10, 20 or 30 unseen cards. The authors **hand-picked those cards to have "simple effects"**, after the model failed on trigger cards such as Lorewalker Cho.
- **Results.** Against the 2020 competition winner, Dynamic Lookahead, it wins **78.0%, 70.7%, 64.0% and 47.5%** with 0, 10, 20 and 30 unseen cards. It wins about 88–98% against the SabberStone MCTS agents.
- **Ablations.** The Prediction Model is worth about 62% head-to-head, and text beats one-hot IDs about 70% head-to-head. A word embedding trained from scratch did "much worse" than MPNet or BERT.

The **AAMAS 2025 extended abstract** ([p2795](https://aamas.csc.liv.ac.uk/Proceedings/aamas2025/pdfs/p2795.pdf), [code](https://github.com/WannianXia/GeneralizableHS)) changes the encoder and the auxiliary loss.

- **Encoder.** It fine-tunes **T5-base** on two tasks: card token → card description, and 5,000+ decklists → **GPT-4-written strategy summaries**. The decklists look like human meta decks, but their source is not stated.
- **Auxiliary loss.** In place of explicit state prediction, it adds a latent next-state loss to self-play Q-learning.
- **Results.** On test decks with up to 50% unseen cards, it wins **96%, 76% and 68%** against tree-search levels 0, 1 and 2. On the same table, GPT-4o wins 60%, 24% and 12%, and Cardsformer wins 82%, 68% and 48%.
- **What is missing.** There are no per-deck numbers, no ablations and no compute figures.

This paper is not clean (human-derived decks, GPT-4 labels, pretrained LM). Cardsformer uses no human data but depends on MPNet.

## Text versus structured representations: no direct study

I found **no study that compares a natural-language encoder with a parsed program, AST or DSL encoding of the same cards or rules for generalisation to unseen items**. I checked card games, Ludii, VGDL/GVGAI, PDDL, text-game RL and cold-start recommendation. Bertram et al. and DraftFM never separate features from text. Cardsformer compares only pretrained text, untrained text and one-hot IDs, even though SabberStone implements every card as code. The closest analogues:

- **Zero-shot classification, attributes versus text for the same unseen classes.** On CUB, hand-annotated attributes reach **50.1%** top-1 while word2vec class embeddings reach **28.4%**. On AWA the figures are 66.7% versus 51.2% ([Akata et al. 2015](https://arxiv.org/abs/1409.8403)). Reed et al. trained text encoders **from scratch** on about ten captions per image. With that much text they beat attributes (**54.3% vs 50.9%**), but with only two captions per image attributes were "competitive" ([Reed et al. 2016](https://arxiv.org/abs/1605.05395)). So structure wins when text is scarce; text catches up only with abundant text.
- **Text games.** On unseen TextWorld games, feeding ground-truth knowledge graphs improved normalised score by **+81.6%** over a text-only agent, against +24% for graphs inferred from text ([GATA, Adhikari et al. 2020](https://arxiv.org/abs/2002.09127)). The ground-truth graph also removes partial observability, so this overstates the effect of structure alone.

## What this changes for our plan

1. **Our ablation would be a first.** No paper isolates text from structure for unseen cards. On the same leave-one-set-out probe, we can compare our clean AST encoder with DraftFM-style hand features and with a bge text embedding (contrast arm). That comparison is publishable on its own.
2. **The literature backs the AST in the clean arm.** Without a pretrained LM, a text encoder over about 30k cards is in the scarce-text regime, where structured inputs beat text by large margins (CUB 50 vs 28; Cardsformer's untrained word embeddings did "much worse"). A parsed tree is the structured option that needs no hand annotation.
3. **Adopt Cardsformer's anti-shortcut trick.** During dynamics pretraining, randomise numeric leaves and card stats so the encoder cannot identify a card by its numbers. Normalise the loss by the number of changed state values.
4. **Dynamics data can be cheap.** About 800k random-action transitions were enough for 186 descriptions. Phase random-play rollouts at that scale cost little.
5. **Stratify evaluation by ability kind.** Cardsformer's failures were triggered abilities, and DraftFM never looked. Report held-out performance separately for vanilla/keyword cards, spells, activated abilities and triggers/statics, and report it with and without reprints. DraftFM leaves the reprint question open.
6. **Expect about 10-point swings between held-out sets, and never pick models on in-distribution validation.** DraftFM's validation ranking did not carry over to held-out sets. Keep set-level paired comparisons, and keep one set untouched as a true test set, which DraftFM lacks.
