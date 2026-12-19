# Card2vec gap follow-up: notes (2026-12-19)

Full texts read: DraftFM PDF (arXiv 2608.19568v1, all 27 pp.), Cardsformer ECAI 2023 PDF (IOS Press, 8 pp.), AAMAS 2025 extended abstract p2795 (3 pp., via Wayback copy of ifaamas.org because aamas.csc.liv.ac.uk did not answer), GATA (arXiv 2002.09127), Reed et al. 2016 (arXiv 1605.05395), Akata et al. 2015 (arXiv 1409.8403), Bertram et al. 2024 (arXiv 2407.05879, re-checked for an ablation only). PDFs were fetched to the session scratchpad only.

---

## Gap 1. DraftFM (Brian Ward, arXiv 2608.19568, v1 20 Aug 2026)

Source: https://arxiv.org/pdf/2608.19568 (HTML: https://arxiv.org/html/2608.19568). Code/artifact: https://github.com/brianward92/draftfm (sealed forecast), protocol tag in https://github.com/brianward92/mtga.

### Card representation (Section 2.2.2, Table 3)
- Every card = **775 numbers = 391 structured + 384 text**. Frozen; computed once per card; never fit on picks.
- Structured blocks (dims): mana value 10 (scaled + buckets 0..8+); mana cost 10 (colored/colorless pips, generic, X/hybrid/Phyrexian flags); color 8; color identity 5; supertypes+types 12 (legendary, snow, basic, nine card types); creature subtypes 129 (128 reserved vocabulary slots + unmatched count); numerical characteristics 9 (scaled P/T/loyalty + missing and variable flags); rarity 5; keyword abilities 167 (166 slots + unmatched count); layout 10 (layout class, DFC flags); **rules-text shape 26** ("text length, line count, and fixed indicators for common functional patterns" -- hand-written pattern flags, not further specified).
- Vocabularies are fit on training-set cards then frozen. Final all-data manifest: subtypes 128/128 filled, keywords 145/166 filled. Unknown keyword/subtype in a new set goes to the "unmatched" counter (HOB: one new keyword, Mountaincycling).
- Multi-face: numeric blocks describe front face; flags record back face presence/type.
- Text: **frozen BAAI/bge-small-en-v1.5** (pretrained sentence encoder, 384-d, L2-normalized) over type line + rules text. Card's own name is replaced before embedding; **reminder text kept** ("may be the only definition available for a new mechanic"); back face appended.
- Explicitly no card ID, set ID, artist, price, image or post-release performance feature.

### Architecture
- Card encoder f_card: LayerNorm -> MLP 775-512-d (GELU, LayerNorm after), shared across all cards.
- Pool: card embeddings + learned count embedding (counts capped at 8), up to 46 distinct cards; **4 learned queries, 4-head cross-attention** (Set-Transformer style, cites Lee et al. 2019); null token for empty P1P1 pool.
- Context: 43 inputs (win-rate bucket, games bucket, format, 7 functions of pack/pick/pool size, 4 pack-shape descriptors) -> MLP 43-128-64.
- Scorer: [e_i; p; e_i * p; h] (3d+64) -> 512 -> 256 -> 1; softmax over the K real cards in the pack. Candidates do not attend to one another. An optional attention tower over the whole set card list was tried and the version without it "performed better" (no number given).
- Widths d in {128, 256, 512}: 979,823 / 1,637,999 / 3,740,783 parameters. Chosen d=256.
- Training: AdamW (beta2 0.98), peak LR 1e-3, warmup 2,000 steps, cosine to 1%; batch 8,192 picks, shard sampling prob proportional to n^0.5; weight decay 0.01; dropout 0.10 in scorer only; label smoothing 0.05; grad clip 1.0; max 4 corpus passes, early stop patience 3; seed 17. Wall clock 2.35 / 3.02 / 6.99 h by width on an Apple Silicon GPU.

### Data
- 17Lands draft_data, 60 set-format files, 32 sets (STX Apr 2021 to MSH Jun 2026), **169,932,378 picks**. BRO, FDN, MSH withheld entirely (12,571,237 picks). Remaining 29 sets: 157,361,141 picks -> **149,483,436 fit** + 7,877,705 internal validation (5% of drafts by hash).
- Scryfall all_cards snapshot 2026-08-08. Cards joined to 17Lands by name, "preferring the printing from the same expansion".
- **Relies on human data: yes** (17Lands human picks; skill buckets used as conditioning). **Pretrained LM: yes** (bge-small). Not usable in our clean arm.

### Held-out protocol
- BRO, FDN, MSH withheld "in their entirety" from picks *and* from feature-vocabulary fitting. Chosen to compare with Bertram (BRO), plus a recent set (MSH) and a core set (FDN).
- **These are development sets, not a test set**: they were used to pick the width. Author says numbers "read optimistic" and "The paper has no never-inspected holdout."
- Evaluation: every pick, no sampling; 95% cluster bootstrap over drafts (B=1000); half-widths <= 0.09 pp on top-1.
- **Reprints**: not removed. Paper says a held-out set includes "some ordinary reprints, mostly staples and basic lands" and argues this gives no advantage because a reprint has no identity, only the same feature vector a novel card with identical features would get; notes that "set-level and card-level novelty are not the same claim". No count of reprints, no reprint-excluded number, no near-duplicate analysis. (Our note: the policy can still have learned the pick behaviour for that exact feature vector from the other sets' picks, so reprints are not neutral; the paper does not test this.)

### Numbers (Table 7 / Table 13, all drafters, formats pooled)
| Set | picks | top-1 d128 | d256 | d512 | top-3 d256 | log loss d256 |
|---|---|---|---|---|---|---|
| BRO | 4,616,619 | 50.63 | **50.83** | 49.89 | 83.58 | 1.3135 |
| FDN | 6,346,832 | 60.15 | **60.37** | 60.56 | 91.13 | 1.0320 |
| MSH | 1,607,786 | 56.71 | **56.67** | 56.79 | 88.22 | 1.1352 |
| mean | | 55.83 | 55.96 | 55.75 | 87.65 | 1.1602 |

- Non-forced picks (d256): BRO 47.33, FDN 57.32, MSH 53.34, mean 52.66.
- In-distribution internal validation top-1: 68.59 / 68.56 / 68.62 (d128/256/512); final all-32-set refit 68.34% (best at step 34,000 of 78,822; 2 h 42 min).
- Uniform chance at P1P1 about 6.7%.
- Width effects tiny (3-set mean spread 0.21 pp); **set-to-set spread ~10 pp** dominates. Internal-validation ordering of widths (512 > 128 > 256) did not match held-out ordering -- "Held-out drafts from sets the model has already seen do not substitute for a whole unseen expansion."
- Positional: agreement at first pick of each pack 0.49-0.59; minimum within first five picks 0.35-0.51; chance-normalized agreement dips until pick 5-6 then rises. Expert-slice picks (win-rate bucket >= 0.55, >= 100 games) are harder: -2.8 / -3.6 / -5.3 normalized pp at P1P1 on BRO/FDN/MSH. Model overconfident everywhere (ECE pack 1 0.068-0.078, pack 3 0.032-0.057).
- HOB forecast (sealed 2026-08-09, ~36 h before Arena): Spearman vs six reviewers 0.399-0.635 (reviewer-reviewer range 0.494-0.785); Kendall tau-b 0.289-0.495 (reviewers 0.409-0.667); within-one-grade 0.415-0.583, below every reviewer pair on 5 of 6. No outcome evaluation yet (promised follow-on).

### Ablations
- **None on representation.** No text-vs-no-text, no features-vs-no-features, no bge-vs-other-encoder, no stats arm. The only ablations are card width d and (unquantified) the set-wide attention tower. The paper's framing: Bertram's best 55.44% on BRO used 16 usage statistics; Bertram's features-only numbers were 33.6-35.6% under single-set training; DraftFM claims the multi-set features-only number (50.83% on BRO) as its first contribution. So BRO 50.8 (features + bge text, 29 sets, no stats) vs Bertram 55.4 (features + SBERT + images + 17Lands stats, 13 sets, 75M picks) is the only cross-paper hint of what usage statistics add (~4.6 pp), confounded by everything else.

### Failure cases / card types
- No per-card-type or per-mechanic error analysis. Only failure-ish observations: BRO is ~10 pp harder than FDN at every width (no explanation offered); expert P1P1 picks hardest; overconfidence. Qualitative HOB disagreements: when DraftFM disagrees with reviewers it is farther down the ladder than reviewers' disagreements with each other.

---

## Gap 2. Cardsformer (Xia, Yang, Ruan, Xing, Xu; ECAI 2023, FAIA 372, pp. 2720-2727)

Source: https://ebooks.iospress.nl/doi/10.3233/FAIA230581 (PDF behind a POST form; open access CC BY-NC). Code: https://github.com/WannianXia/Cardsformer. No arXiv version found.

### Card text encoding
- **Pretrained MPNet sentence embedding** (Song et al. 2020) of each entity's description l_i; README shows embeddings precomputed (frozen). Entity = concatenation of numeric feature vector c_i (attack, health, 0/1 flags such as Divine Shield/Stealth, plus Source/Target action flags) and l_i.
- Linear embeddings to a 320-d token: **64 from c_i + 256 from l_i**; 4 entity types (hand card, minion, hero, secret; hero powers treated as hand cards, weapons folded into hero).
- Both Prediction Model and Policy Model: **4-layer Transformer encoder, 8 heads, FFN 512**, linear decoder. (Parameter count not stated; by these dims roughly a few million.)

### Prediction target
- Supervised: input (o_t, a_t) -> o_{t+1}, but **only "selected values" of the numeric vector c of hero and minion entities** (not hand/deck, which are stochastic). Loss: squared error summed over predicted values, divided by N_a = number of values that actually changed between o_t and o_{t+1} (Eq. 2), so actions that change little are not swamped.
- **Stat-randomization trick**: at the start of each episode they "randomly initialize the stats of each card entity" so c_i cannot act as a card identifier and the model "must query l_i" to predict the effect.
- Policy Model takes state, action and the frozen Prediction Model's predicted next state; trained with Deep Monte-Carlo Q-learning (DouZero style), reward only +1/-1 at game end, gamma = 1.

### Trajectories
- **Random actions, not human data.** "We collect offline game trajectories by performing random actions at each state" between two random training decks: **10,000 games, ~800,000 labelled pairs**; Prediction Model trained 5,000 epochs on it.
- Policy: **self-play**, 100M frames, ~2,500 frames/s, **~11 h on 8 Titan XP GPUs + 64 CPU cores**. Inference 0.053 s/move on i5-11400 + GTX 1660S.
- Engine: PyStone (on SabberStone). Mulligan skipped. Agent is deck-agnostic.
- **Human data: no. Pretrained LM: yes (MPNet).**

### Train / untrained split
- Training: 20 decks across 9 classes, Classic + Basic cards; "these cards and their derivatives are described in 186 different sentences".
- Test: 3 decks with **10, 20, 30 unseen cards** replacing originals (30 = all cards unseen). Unseen cards have different descriptions, but **were hand-restricted to "simple effects that do not rely on unique triggers"** because the Prediction Model is limited. Example works: Drain Life ("Deal 2 damage, and restore two health"). Example fails: Lorewalker Cho (copy spells on cast trigger). Not a set-based or random split; list in repo.

### Numbers (Table 1, win rate of Cardsformer, 1,000 games, sd over 100-game blocks)
| Opponent | 0 unseen | 10 | 20 | 30 |
|---|---|---|---|---|
| Dynamic Lookahead (HS AI Competition 2020 winner) | 78.0 +/- 2.5 | 70.7 +/- 2.2 | 64.0 +/- 4.0 | **47.5 +/- 2.6** |
| Aggressive MCTS agent | 92.9 | 98.4 | 96.8 | 97.4 |
| Controlling MCTS agent | 94.1 | 89.6 | 87.7 | 89.7 |

Note the baselines use the simulator with every card implemented, i.e. they are not "unseen" for them.

### Ablations
- Full Cardsformer vs "Language Only" (no Prediction Model) vs "One-Hot Policy" (card-ID one-hot instead of text, no Prediction Model). Fully trained (100M frames): full beats Language Only ~62%, beats One-Hot ~70% on training decks. Full matches fully-trained Language Only after ~20M frames, One-Hot after ~10M. On unseen-card decks the gap vs Language Only is "larger" (Fig. 3d-f; numbers only in plots). One-Hot cannot be run on unseen cards.
- Text encoder ablation: MPNet vs mean-pooled BERT vs **word embedding without pre-training**: untrained word embedding "performs much worse" on both Prediction Model loss and policy Elo (10M-frame runs); MPNet ~= BERT for policy, slightly better for prediction loss. Numbers only in plots.
- SHAP: policy puts most credit on the Prediction Model's outputs (predicted opponent hero health is the #1 feature).

### Limitations stated
- Prediction data is limited cards + random actions; fails on effects "triggered by unique conditions".

### AAMAS 2025 extended abstract (p2795)
Xia, Fang, Guo, Du, Xu, "Integrating Large Language Models with Reinforcement Learning for Generalization in Strategic Card Games", AAMAS 2025 pp. 2795-2797. https://aamas.csc.liv.ac.uk/Proceedings/aamas2025/pdfs/p2795.pdf (also www.ifaamas.org path). Code: https://github.com/WannianXia/GeneralizableHS. A longer version, "Language-Guided Value with Latent Dynamics for Textual Card Game Agent", is on IEEE Xplore (doc 11729694; not readable here).
- Proposal: fine-tune **T5-base** on two datasets: (a) card dataset, each card as a unique token -> its description; (b) **5,000+ decks** converted to a formal description, with **GPT-4-generated strategy summaries** as targets. Use the T5 encoder (mean pool + L2 norm) for card and deck embeddings. Repo's training_decks.json has 5,032 real-looking meta deck lists; provenance not stated (very likely human-built decks).
- Agent: representation module f(o,a) -> h; Q head; **world-model head predicts next latent** h_{t+1}, target = encoder of o_{t+1} with action masked, cross-entropy loss, weighted beta. Self-play Monte Carlo returns.
- Evaluation: 5 testing decks with varying unseen fractions, up to 50% unseen. Table 1 win rates on testing decks vs SabberStone tree-search AI levels 0/1/2:

| Tree search | Their agent | GPT-4o | Cardsformer |
|---|---|---|---|
| Level 0 | 96% | 60% | 82% |
| Level 1 | 76% | 24% | 68% |
| Level 2 | 68% | 12% | 48% |

- No per-deck breakdown, no game counts, no ablation, no compute numbers in the abstract.
- **Human data: probably yes (deck lists) + GPT-4 labels + pretrained T5.** Not clean.

---

## Gap 3. Text vs structured representation of the same items, for unseen items

Search covered: card games (MTG, Hearthstone, LOCM), Ludii/ludemes, VGDL/GVGAI, PDDL, text-game RL (TextWorld, RTFM, Messenger), cold-start recommendation (KG vs text), zero-shot classification (attributes vs text), code ML.

**Verdict: no study directly compares a natural-language encoder of card/rule text with an encoder of a parsed program/AST/DSL of the same cards or rules for generalization to unseen items.** Not in MTG (Bertram 2407.05879 and DraftFM never separate features from text; mtgda concatenates MPNet + mechanic flags with no ablation), not in Hearthstone (Cardsformer compares pretrained text vs untrained text vs one-hot ID, never a structured effect encoding, although SabberStone has every card implemented in C#), not in Ludii (work maps NL -> Ludii, e.g. https://arxiv.org/html/2407.17404v2, or generates games, GAVEL https://arxiv.org/html/2407.09388; no NL-vs-ludeme transfer comparison), not in VGDL (GVGAI-LLM https://arxiv.org/html/2508.08501v2 converts VGDL to NL for LLM agents, no head-to-head), not in recommendation (Firzen https://arxiv.org/pdf/2410.07654 adds text, image, KG features but does not isolate KG vs text).

Closest analogues, with numbers:

1. **Zero-shot image classification, human attributes vs text, same unseen classes** (best-studied version of this question).
   - Akata et al. 2015, "Evaluation of Output Embeddings for Fine-Grained Image Classification", https://arxiv.org/abs/1409.8403, Table 3 (SJE, GoogLeNet features, top-1 per-class on unseen classes): **CUB: attributes 50.1, binary attributes 37.8, word2vec 28.4, GloVe 24.2, bag-of-words 22.1, WordNet 20.6. AWA: attributes 66.7, word2vec 51.2, GloVe 58.8.** Combining embeddings: AWA 73.9, CUB 51.7. Text here = unsupervised word vectors of class names from Wikipedia/bird corpora.
   - Reed et al. 2016, "Learning Deep Representations of Fine-grained Visual Descriptions", https://arxiv.org/abs/1605.05395, Table 1 (CUB, 50 unseen classes, top-1, DA-SJE / DS-SJE): attributes **50.9 / 50.4**; word2vec 38.7 / 38.6; bag-of-words 43.4 / 44.1; Char-CNN-RNN 54.0 / 54.0; Word-LSTM 52.2 / 53.0; **Word-CNN-RNN 54.3 / 56.8**. Text encoders trained **from scratch** (no pretraining) on ~10 collected captions per image (~118k captions). With fewer captions, attributes were "competitive when two captions per-image are available"; text overtook only with ten. For retrieval attributes still best (50.0 AP@50 vs 48.7).
   - Reading: compact structured descriptions beat weak or scarce text by a lot (50 vs 28); text only catches up when there is a lot of per-class text and a high-capacity encoder. Both sides use human annotation.
2. **Text-game RL, ground-truth knowledge graph vs text observation**: GATA (Adhikari et al., NeurIPS 2020), https://arxiv.org/abs/2002.09127, Table 2, TextWorld cooking games, test games unseen. Normalized test score averaged over 5 difficulty levels, relative to text-only Tr-DQN: GATA (graph inferred from text) +24.2% at best; **GATA-GTF (ground-truth graph as input) +81.6%** (100 training games: level 1 95.0 vs 62.5; level 3 70.0 vs 38.3; level 5 52.8 vs 34.6). Confound: the ground-truth graph is also the full state (removes partial observability). This compares state representations, not item descriptions.
3. **Within card games, text-encoder quality**: Cardsformer's ablation (above): untrained word embedding over 186 sentences "much worse" than pretrained MPNet/BERT. Implies that without pretraining, a text encoder over a small card corpus is weak -- precisely the regime our clean arm is in -- but no structured alternative was tested.
4. **Code ML** (token sequence vs AST of the same program) is already covered in the main report (Chirkova & Troshin: sequential relative attention over linearized AST won 3/4 tasks). That is AST vs tokens of the same formal text, not NL vs program.

Human data in these analogues: CUB/AWA attributes and captions are human annotations; GATA uses TextWorld simulator graphs (no human data). None relevant to our clean-arm constraint except as evidence about representations.

---

## Leads not pursued
- IEEE journal version of the AAMAS paper (doc 11729694) -- may contain ablations and per-deck numbers; Xplore returned 418 to the fetcher.
- DraftFM promised a HOB outcome follow-on note; not yet out as of this writing (search found none).
- SabberStone's C# card implementations + Hearthstone card text would allow exactly the missing NL-vs-program experiment in Hearthstone; card2code (Ling et al. 2016) already pairs HS card text with Python implementations (https://github.com/deepmind/card2code).
