# Prior work: learned card/item representations in card games and game AI; ML for MTG drafting and play

Legend for each work: **Human data?** (which) | **Card rep:** ID/lookup vs content (text / attributes / parsed rules) | **Unseen cards tested?**

## Q1. MTG card embeddings (card2vec-style, text-based, generative)

### Takeaway
There is no published "card2vec from self-play" for MTG. Existing MTG card embeddings are either (a) learned per-card IDs inside human-pick models, or (b) frozen off-the-shelf text embeddings (Sentence-BERT/MPNet, word2vec, GloVe) concatenated with hand-built numeric/mechanic features. Nobody found here encodes a *parsed rules AST*; the closest is mtgda's "207 deterministic mechanic flags".

### Cited Findings
- **Bertram, Fürnkranz & Müller, "Learning With Generalised Card Representations for MTG" (arXiv 2407.05879, 2024, IEEE CoG 2024).** Compared card inputs to a Siamese/triplet-loss pick model: one-hot ID, fixed random 1024-d vectors, hand-coded "features" (numeric + categorical attributes + Sentence-BERT embedding of card text, 1306 dims), image autoencoder latents (32/1024-d), and a 16-d "meta" vector of 17Lands usage stats (pick rate, win rates). — [arXiv HTML](https://arxiv.org/html/2407.05879v1)
  - Human data: YES — ~100M picks from 14 sets (M19 from Draftsim, rest from 17Lands). Content-based: YES (text+attributes+image). Unseen: YES.
  - Top-1 human-pick accuracy on fully unseen sets: random vectors 23.79%, image 31.10%, **features (attributes + SBERT text) 33.57%**, meta (human stats) 42.14%, features+meta+image 42.87%. Large-corpus pretraining gave 55.44% on held-out BRO. — [arXiv HTML](https://arxiv.org/html/2407.05879v1)
  - On *seen* sets representation barely matters: one-hot 67.80% vs random 67.87% vs ~68% for rich representations (NEO). — [arXiv HTML](https://arxiv.org/html/2407.05879v1)
  - Fine-tuning on a new set sped adaptation but did not raise peak accuracy; fine-tuning on one set reduced accuracy on others. — [arXiv HTML](https://arxiv.org/html/2407.05879v1)
- **mtgda / "MTG Draft Assistant v3" (pier-tmp/pier97, GitHub + HuggingFace).** Card vector = 543 dims: 320-d MPNet text projection + 16 numeric features + 207 deterministic mechanic flags; 2-layer causal transformer pick ranker. Trained on 17Lands data from 30 sets; SOS and MSH held out chronologically. Known-set test top-1 68.26% / top-3 95.17%; SOS holdout 50.49% / 85.41%; MSH 51.50% / 85.95% (≈17–18 pt top-1 drop on new sets). — [GitHub](https://github.com/pier-tmp/mtgda); [HF](https://huggingface.co/pier97/mtgda)
  - Human data: YES (17Lands). Content-based: YES (text + features + mechanic flags). Unseen: YES (whole sets).
- **DraftFM (Brian Ward, arXiv 2608.19568, Aug 2026).** "Foundation model for day-zero drafting": ~1.6M-param discrete-choice policy scoring cards in the pack conditioned on pool/draft state. **No card IDs, no set IDs, no usage stats**: each card is a frozen 775-d vector from public card record + structured features + fixed text embedding. Trained on ~149M human picks from 29 expansions; three fully withheld expansions got top-1 50.8%, 60.4%, 56.7% (chance at P1p1 ≈7%). Published a The Hobbit sealed ranking ~36 h before Arena release; agreement with six expert reviewers ≈ inter-reviewer agreement. — [arXiv abs](https://arxiv.org/abs/2608.19568)
  - Human data: YES (source not named in abstract; likely 17Lands — unverified). Content-based: YES. Unseen: YES (day-zero sets).
- **Rigaux & Kashima, "Predicting Drafted Deck Strength for MTG" (arXiv 2607.04782, July 2026, IEEE CoG 2026).** Encoder producing "set-contextualized card embeddings" from the draft decision sequence to predict deck outcome; beats linear baselines; first learned benchmark for draft deck outcome prediction. Code: github.com/akulen/MtGDraftEncoder. — [arXiv abs](https://arxiv.org/abs/2607.04782)
  - Human data: YES ("large-scale real-world data"; source not given in abstract). Card rep: unclear from abstract. Unseen: not addressed.
- **EDH-LLM (Evelyn Yee, blog/project).** Word2Vec over card text to rank cards by similarity to a commander, combined with ChatGPT synergy ranking. — [Project page](https://evelynyee.github.io/edh-llm)
  - Human data: none for embedding (card text); content-based: YES (text); unseen: n/a.
- **Stanford CS230 (2021) project**: GloVe embeddings of card text to study creature balance. — [Report PDF](https://cs230.stanford.edu/projects_spring_2021/reports/19.pdf)
- **Card generation (evidence models learn card-text grammar):** Talcos (MTGSalvation, 2015) trained a char-RNN on every printed card; it produced novel, often well-formed cards but also "profoundly useless" ones; RoboRosewater account posts generated cards daily. — [Gizmodo](https://gizmodo.com/a-neural-network-designs-magic-the-gathering-cards-an-1719184054); [Boing Boing](https://boingboing.net/2015/11/04/magic-cards-generated-by-neura.html); [MTGSalvation thread](https://www.mtgsalvation.com/forums/magic-fundamentals/custom-card-creation/612057-generating-magic-cards-using-deep-recurrent-neural?page=43). Follow-ons: char-LSTM [LSTMTG](https://github.com/SNUDerek/LSTMTG), GPT-2 [mtg-gpt-2-cloud-run](https://www.Github.com/minimaxir/mtg-gpt-2-cloud-run).
  - Human data: card text only (not play data). Content: text. These show syntax/templating is learnable from ~20–30k cards, not that semantics (power level) is.

### Inferences
- The consistent result across Bertram 2024, mtgda and DraftFM: content-based card vectors let a model score unseen cards at ~50–60% human top-1 vs ~68% on seen cards. The gap is the cost of not having identity/stat information; the content part carries real but incomplete signal.
- In Bertram 2024, content-only features (33.6%) were much weaker than 17Lands meta stats (42.1%) on unseen cards — but meta stats are human data and unavailable day-zero, so for this project the content-only number is the relevant baseline. Bigger/more diverse training (14→29–30 sets) appears to close a lot of that gap (DraftFM 51–60%, mtgda ~51%), though these are not directly comparable splits.
- All MTG content encoders found use *frozen generic text encoders + flags*; a structure-aware encoder over a parsed AST (tree/graph net or transformer over linearized AST) trained with self-supervised + self-play signals is, as far as I found, unexplored for MTG.
- Everything listed in Q1/Q2 with numbers trains on human picks; for this project those works are useful for the *representation design* and as evaluation yardsticks (human pick agreement on held-out sets), not as training recipes.

### Gaps
- No word2vec-on-decklists ("deck co-occurrence card2vec", EDHREC/MTGTop8 style) primary source found in this session; such hobby projects likely exist but were not located/verified.
- DraftFM full paper (baselines, exact feature list, whether the text embedder is SBERT/LLM, data source) not read — only the abstract.
- No published embedding of MTG cards from a rules-engine AST (Forge/XMage/phase script) found.

## Q2. MTG drafting ML (Draftsim, Saxe, 17Lands, CubeCobra, LLMs)

### Takeaway
Early draft bots (2019–2021) used ID-indexed vectors per set and cannot handle new cards; 2024–2026 work moved to content-based card vectors for cross-set generalization. All of them are supervised on human picks; none found learns drafting purely from self-play outcomes in MTG (that exists only for the toy game LOCM, see Q3).

### Cited Findings
- **Ward, Brooks, Troha, Mills, Khakhalin, "AI solutions for drafting in MTG" (arXiv 2009.00655, 2020; IEEE CoG 2021).** Note: the prompt's "Ward & Cowling" draft paper does not exist; the authors are Henry N. Ward et al. (Cowling's MTG work is on MCTS play, not covered by sources found here). 5 bots: Random, RaredraftBot, DraftsimBot (expert hand-tuned ratings + color commitment), BayesBot, NNetBot. NNetBot input = collection as count vector indexed by card ID (S=265 cards of one set, M19), 3 dense layers, output one-hot over the set; 64.7% test top-1 on 21,590 Draftsim drafts, best of the bots. — [arXiv PDF](https://arxiv.org/pdf/2009.00655)
  - Human data: YES (>100k anonymized Draftsim drafts). Card rep: ID (per-set index). Unseen: NO (architecture cannot).
- **Ryan Saxe's draft bot.** Early repo "MagicDraftBot"; a Towards Data Science write-up reports a human-trained pick model at ~60% accuracy where each card was just an integer ID, with the author suggesting MTGJSON features to learn similarity. — [GitHub](https://github.com/RyanSaxe/MagicDraftBot); [TDS article](https://towardsdatascience.com/teaching-an-ai-to-draft-magic-the-gathering-ba38b6a3d1f3); [Draftsim on Saxe's model](https://draftsim.com/ryan-saxe-bot-model/)
  - Human data: YES. Card rep: ID. Unseen: NO. (Authorship of the TDS article as Saxe not confirmed by search snippet.)
- **Bertram et al. contextual preference ranking (arXiv 2105.11864, 2021)** — Siamese pick/deck model, one-hot cards; precursor to the 2024 generalised-representation paper. — [arXiv](https://arxiv.org/pdf/2105.11864v2.pdf); the 2024 paper reports >2 pt improvement on M19 over it. — [arXiv HTML 2407.05879](https://arxiv.org/html/2407.05879v1)
  - Human data: YES. Card rep: ID. Unseen: NO.
- **Bertram HF Space "MTG_Drafting_AI"**: loads precomputed card encodings + MLP with cross-attention — deployed version of the generalised-representation model. — [HF Space](https://huggingface.co/spaces/TimoBertram/MTG_Drafting_AI/blob/main/src/helpers.py)
- **UrzaGPT (Timo Bertram, arXiv 2508.08382, Aug 2025).** LLM drafting: prompt lists pool + pack by card names or full text. Zero-shot GPT-4o 43% (names) vs **38% with full card text** (random 22.1%); Llama-3-8B zero-shot 13% (illegal picks). LoRA fine-tuned on 1M 17Lands NEO picks: Llama-3-8B 66.2%, Mistral-7B 64.3%, vs domain-specific contrastive SOTA ~68%. Unseen sets not tested. — [arXiv HTML](https://arxiv.org/html/2508.08382v1)
  - Human data: YES (17Lands NEO). Card rep: text/names in prompt (content). Unseen: NO.
- **CubeCobra**: its analysis page says an ML "Recommender" powers draftbots and deckbuilding and flags core cards. — [CubeCobra analysis](https://cubecobra.com/cube/analysis/ModifiedCardCube)
- **"Magic arena bot drafting" (LessWrong post)** — hobby write-up of an Arena draft bot. — [LessWrong](https://www.lesswrong.com/posts/mLzA746mERFsZEq8j/magic-arena-bot-drafting) (not read in detail).

### Inferences
- History mirrors the user's motivation: ID-based bots hit ~65–68% on seen sets but need retraining per set; content-based bots trade ~10–18 pts on new sets for day-zero capability.
- UrzaGPT's finding that full text did *worse* than names zero-shot for GPT-4o suggests raw oracle text is a noisy input for pick quality unless the model is trained; a compact structured representation (the AST) may be a better substrate than prose.

### Gaps
- CubeCobra/mtgml architecture (I recall it learns per-card embeddings from CubeCobra cube lists/decks, i.e., ID + human-curation data, but could not verify — mtgml repo URL tried returned 404).
- 17Lands' own pick-rating models (e.g., their "bot" / ratings) — no primary description found.
- MTG Arena's built-in draft bot — no public technical description found.

## Q3. MTG play AI and other card games (LOCM, Hearthstone, etc.)

### Takeaway
Play-side MTG ML is thin: hobby AlphaZero-on-XMage (deck-local), a 2026 Gym benchmark with PPO, and no public descriptions of Forge/Arena AI internals in sources found. Hearthstone has the two most relevant precedents for this project: word2vec card embeddings from card text feeding a self-play-trained value net (2018), and Cardsformer (ECAI 2023), which grounds card descriptions in a learned transition model to generalize to untrained cards. LOCM showed drafting can be learned by pure self-play RL, but with a small fixed card pool.

### Cited Findings
- **MageZero (WillWroble, 2025–2026)** — AlphaZero-style MCTS + PyTorch net on an XMage fork; loop = XMage self-play → HDF5 → train → Flask server back to XMage. Self-described as "deck-local": must be trained per deck. — [relatedrepos listing](https://relatedrepos.com/gh/WillWroble/MageZero); FAQ mirror [neura.market](https://www.neura.market/directories/md-directory/architecture-md-magezero-faq-goals-monpkk87) (403 on fetch; details from search snippet)
  - Human data: NO (self-play). Card rep: not confirmed (deck-local implies ID/feature over a fixed deck). Unseen: NO.
- **MTG-Causal-RL (da Costa Cunha, Mian, French, Liu; arXiv 2605.06066, May 2026).** Gymnasium MTG benchmark; 3,077-d partial observation, 478-action masked space; masked PPO and CGFA-PPO beat random/heuristic; reports leave-one-out transfer gaps. — [arXiv abs](https://arxiv.org/abs/2605.06066)
  - Human data: not stated (appears self-play/baseline opponents). Card rep: fixed-size vector (details not in abstract). Unseen: leave-one-out transfer mentioned.
- **Świechowski, Tajmajer, Janusz, "Improving Hearthstone AI by Combining MCTS and Supervised Learning" (arXiv 1808.04794, 2018, IEEE CIG 2018).** Cards embedded by **skip-gram word2vec over card text descriptions**, 10-d (>16 dims gave negligible gain); 750-d state vector → value net (256-128-64, tanh) predicting winner. Training data entirely bot games: 3.5M samples from cheater-MCTS bots over 400 decks (val acc 0.76); iterated self-improvement (MCTS → value net → better MCTS, 3000 games/iteration, 1M FIFO buffer) reached 0.775/0.794 accuracy per player for one deck type; value net improved MCTS win rate by up to 9 pts. Separate per-deck networks were more accurate than a general one. — [arXiv PDF](https://arxiv.org/pdf/1808.04794)
  - Human data: NO (text + bot self-play). Card rep: content (text word2vec). Unseen: not tested.
- **Cardsformer (Xia, Yang, Ruan, Xing, Xu; ECAI 2023, FAIA vol. 372 pp. 2720–2727).** "Grounding Language to Learn a Generalizable Policy in Hearthstone": a Prediction Model trained on offline trajectories maps card descriptions to predicted state transitions; a Policy Model uses it to generalize to unseen cards; reported to beat SOTA incl. with untrained cards in deck; releases PyStone engine. — [IOS Press](https://ebooks.iospress.nl/pdf/doi/10.3233/FAIA230581)
  - Human data: trajectories' source not stated on landing page. Card rep: content (text → LM, inspired by LLM knowledge rep). Unseen: YES (untrained cards).
- **Hearthstone card2vec (peter1591, GitHub hobby)** — goal: learn card embeddings "from game engine itself" without human expert games, feeding a win/loss evaluator; no results posted. — [GitHub](https://github.com/peter1591/hearthstone-card2vec)
- **Jakubik (FedCSIS/AAIA'18 Hearthstone deck win-rate challenge)** — deck encoder using word-occurrence vector of card text. — [annals-csis](https://annals-csis.org/proceedings/2018/drp/pdf/365.pdf)
  - Human data: challenge data (bot matchups per 1808.04794's description). Content: text bag-of-words.
- **Legends of Code and Magic (LOCM).** Kowalski & Miernik summarize 5 years of competitions (CodinGame, IEEE CEC, IEEE CoG 2019–2022) for this small research CCG. — [arXiv 2305.11814](https://arxiv.org/abs/2305.11814)
  - **Vieira & Chaimowicz (SBGames 2019)**: pure RL for LOCM, draft and battle policy networks trained simultaneously by self-play. — [SBGames 2019](https://www.sbgames.org/sbgames2019/files/papers/ComputacaoShort/198299.pdf)
  - **Vieira, Tavares, Chaimowicz (SBGames 2020/2021; "Drafting in CCGs via RL")**: three DRL drafters differing in history handling (history-aware state enumerating past picks for synergy; history-oblivious; LSTM), trained in self-play, judged by deck win rate with fixed battle agents; reported to outperform the best prior agents. — [SBGames 2020](https://www.sbgames.org/proceedings2020/ComputacaoFull/209690.pdf); [SBGames 2021](https://www.sbgames.org/proceedings2021/CTDMestrado/218333.pdf)
  - Evolving evaluation functions for LOCM. — [arXiv 2105.01115](https://arxiv.org/pdf/2105.01115)
  - Human data: NO. Card rep: LOCM cards are given as attribute vectors (cost/attack/defense/keywords etc. — standard LOCM observation; not re-verified this session). Unseen: no (fixed ~160-card pool).

### Inferences
- The 1808.04794 recipe (text-derived card embedding → value net trained by iterated self-play MCTS) is the closest published analogue to a human-data-free card2vec pipeline, and it worked with very small embeddings (10-d); its weakness was that per-deck nets beat a general net, i.e., the shared card representation was not carrying enough.
- Cardsformer's idea — learn what a card *does* by predicting engine state transitions from its description — is directly implementable on phase-rs and is self-supervised from engine rollouts (no human data), making it the strongest template for a "dynamics-grounded card2vec".
- LOCM is the only evidence that a draft policy can be learned end-to-end from self-play deck win rate; it used a tiny fixed card pool, so scale to 36k cards is untested.

### Gaps
- Forge AI, MTG Arena AI, phase-rs's own AI: no technical primary sources retrieved (Forge AI is known to be hand-written heuristics with card-script AI hints, but not verified here).
- Cowling et al. MCTS for MTG (Ward & Cowling, "Monte Carlo search applied to card selection in MTG", IEEE CIG 2009; Cowling, Ward, Powley 2012 ensemble determinization) — known from memory, not fetched this session.
- Yu-Gi-Oh, Slay the Spire, Gwent, Shadowverse, Pokémon TCG ML: not covered within the tool budget.
- Cardsformer: language model used, trajectory source, and numeric unseen-card results not obtained (only landing page read).

## Q4. Entity/unit encoders in large game-AI systems (AlphaStar, OpenAI Five)

### Takeaway
Both flagship RL systems represent entities as **type-ID embedding + attribute features**, processed by a set encoder (transformer in AlphaStar, pooled per-entity MLPs in OpenAI Five), trained purely by RL/self-play (AlphaStar also by human imitation first). Neither generalizes to unseen unit types; they assume a fixed type vocabulary.

### Cited Findings
- **AlphaStar entity encoder**: transformer (3 layers, 2 heads, dim 128) over per-unit features (unit_type, attributes, alliance, health, was_selected, …); output = per-entity embeddings (used as keys by a pointer network for unit selection) + mean-pooled linear 256-d summary. — [Yekun's AlphaStar notes](https://cyk1337.github.io/notes/2019/07/21/RL/DRL/Decipher-AlphaStar-on-StarCraft-II); [TStarBot-X](https://arxiv.org/pdf/2011.13729)
  - Human data: YES (AlphaStar supervised pretraining on human replays, then league RL). Rep: type ID embedding + attributes. Unseen: NO.
- **OpenAI Five**: observations encode what a human sees (unit health, position, …); abilities and items are embedded by type and combined with stats (cooldown, charges), then concatenated/pooled; chosen action embedding is dotted with unit embeddings to pick targets; one policy shared across 5 heroes with a "which hero" input; supported 17 of 117 heroes. — [arXiv 1912.06680 / ar5iv](https://ar5iv.labs.arxiv.org/html/1912.06680); [network architecture PDF](https://cdn.openai.com/research-covers/openai-five/network-architecture.pdf)
  - Human data: NO (pure self-play). Rep: type ID + stats. Unseen: NO (restricted hero pool).
- Generalization of transformer-over-entities to variable action sets: "Transformers as Policies for Variable Action Environments". — [ar5iv 2301.03679](https://ar5iv.labs.arxiv.org/html/2301.03679); entity-based RL in other domains: [arXiv 2410.17647](https://arxiv.org/pdf/2410.17647)

### Inferences
- The architectural lesson that transfers: encode each card as a token (embedding of its content), process the board/hand/pack as a *set* with a transformer, use the per-card output embeddings as pointer keys for actions (pick this card, target this permanent). For card2vec, replace the type-ID lookup with an AST encoder so the vocabulary is open.
- A practical hybrid used implicitly by all these systems (ID embedding + attributes) suggests: content encoder output + optional residual per-card ID embedding learned in self-play, with the ID part dropped (or zero-initialized) for unseen cards.

### Gaps
- Exact OpenAI Five appendix text on hero/unit ID lookup tables not fetched (diagram summary only).
- hero2vec / Dota-LoL item embeddings from draft co-occurrence: not searched within budget.

## Q5. Transferable lessons / reported numbers on content-based generalization

### Takeaway
Quantitatively: content-based card vectors reach ~50–60% human-pick top-1 on fully unseen MTG sets vs ~65–68% for seen sets (Bertram 2024, mtgda 2025–26, DraftFM 2026); representation choice is irrelevant when all cards are seen but decisive for unseen ones. All of these numbers come from human-supervised models; no human-data-free MTG card encoder evaluation exists.

### Cited Findings
- Representation barely matters on seen cards (one-hot 67.80% vs rich ~68%), matters strongly on unseen (random 23.79% vs features 33.57% vs all 42.87%). — [Bertram et al. 2024](https://arxiv.org/html/2407.05879v1)
- Unseen-set top-1: mtgda 50.5–51.5% (vs 68.3% known); DraftFM 50.8/60.4/56.7%. — [mtgda](https://github.com/pier-tmp/mtgda); [DraftFM](https://arxiv.org/abs/2608.19568)
- LLM zero-shot on card text underperforms names (38% vs 43%, GPT-4o); fine-tuned 8B LLM ≈ domain model on seen set (66.2% vs ~68%). — [UrzaGPT](https://arxiv.org/html/2508.08382v1)
- Text-word2vec card embeddings of only 10 dims sufficed for a self-play value net in Hearthstone; per-deck nets beat a shared net. — [Świechowski et al. 2018](https://arxiv.org/pdf/1808.04794)
- Grounding card text in predicted state transitions improved generalization to untrained Hearthstone cards. — [Cardsformer, ECAI 2023](https://ebooks.iospress.nl/pdf/doi/10.3233/FAIA230581)

### Inferences
- Suggested evaluation protocol borrowed from the literature, compatible with the no-human-training rule: train card2vec + agents with self-play only on sets A; report (i) self-play win-rate/value accuracy on held-out sets B, and (ii) human-pick top-1 agreement on held-out 17Lands sets purely as a yardstick, comparing against the published ~50–60% (human-trained, content-based) and ~23% (random-vector) reference points.
- Self-supervised objectives suggested by prior work: (a) masked/contrastive modeling over the AST (analogous to the text-embedding baselines but structure-aware), (b) dynamics prediction from engine rollouts (Cardsformer), (c) value-prediction pressure from self-play (1808.04794, OpenAI Five), (d) co-occurrence in self-play-built winning decks (deck2vec analogue without human decklists).

### Gaps
- No head-to-head of text-LM embedding vs structured/parsed-rules embedding for any card game was found.
- No study found measuring how card-embedding quality affects self-play *playing* strength on unseen cards in MTG.
