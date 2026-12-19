# Generalizing learned item embeddings to unseen items, and how to evaluate them (card2vec context)

Researched 2026-12-19. About 20 tool calls. Numbers below come from the pages I fetched. Where I only saw an abstract or a search snippet, the entry says so.

## Q1. Cold-start / inductive item embeddings in recommender systems

### Takeaway
The recommender systems field has settled on one recipe for cold start. A content encoder produces an embedding in the same space as learned ID embeddings, and it is trained so that it can stand in for the ID embedding. Methods that do this include DropoutNet, Heater, Meta-Embedding, MWUF and CLCRec. A learned ID or residual term is kept for items that have data. Recent evidence (Yuan et al. 2023) says strong end-to-end-trained content encoders can match ID models even on warm items. That narrows the gap between content and ID embeddings, but it does not remove the reason to keep a residual.

### Cited Findings
- **DropoutNet (Volkovs, Yu, Poutanen, NeurIPS 2017).** Treats cold start as a missing-data problem. During training, dropout is applied to the preference/ID inputs, so the network learns to rely on content when those inputs are absent. The authors report it is "comparable to state-of-the-art on warm start while significantly outperforming it on cold start". It can sit on top of any existing latent model; the official code uses pretrained WMF as the preference input. A reviewer questioned why cold-start recall beat warm-start recall on CiteULike. — [NeurIPS paper](https://proceedings.neurips.cc/paper/2017/file/dbd22ba3bd0df8f385bdac3e9f8be207-Paper.pdf); [reviews](https://papers.nips.cc/paper_files/paper/2017/file/dbd22ba3bd0df8f385bdac3e9f8be207-Reviews.html); [code](https://www.github.com/layer6ai-labs/DropoutNet)
- **Heater (Zhu, Sefati, Saadatpanah, Caverlee, SIGIR 2020).** Maps auxiliary attributes into the representation space of a pretrained CF model. The mapping uses a mixture-of-experts transformation with a per-item gate, plus "randomized training" (in the same spirit as DropoutNet) and a similarity constraint to the CF embedding. Results on three datasets beat the state of the art (abstract level only). — [paper (NSF PAR)](https://par.nsf.gov/servlets/purl/10180431); [slides](https://zziwei.github.io/pubs/Ziwei_SIGIR_2020_Cold_slides.pdf); [dblp](https://dblp.org/rec/conf/sigir/ZhuSSC20.html)
- **Meta-Embedding (Pan et al., SIGIR 2019).** A generator produces the *initial* ID embedding for a new ad from its content and attributes. It is meta-trained on old ads by simulating a cold-start phase and then a warm-up phase, so the generated embedding scores well immediately and also adapts quickly after a few labelled examples. It improved cold-start and warm-up performance for six CTR models, from FM to DeepFM, on three datasets. I did not retrieve exact numbers. — [arXiv 1904.11547](https://arxiv.org/abs/1904.11547v1); [code](https://github.com/Feiyang/MetaEmbedding)
- **MWUF, "Learning to Warm Up Cold Item Embeddings" (Zhu et al., SIGIR 2021).** Meta scaling and shifting networks transform cold item ID embeddings toward the warm feature space. Hot items are unaffected. In the ablation (CIKM2019 EComm with Wide&Deep), scale beats shift, both beat init-only, and the full model is best. I did not retrieve headline AUCs. — [arXiv 2105.04790](https://arxiv.org/abs/2105.04790v1)
- **CLCRec (Wei et al., ACM MM 2021).** Learns cold-item representations by maximizing a lower bound on two mutual-information terms: user collaborative vs. item collaborative embedding, and item feature representation vs. collaborative embedding. This is a contrastive "content encoder mimics CF embedding" objective. It reports gains over prior methods on four datasets in warm and cold settings. — [arXiv 2107.05315](https://arxiv.org/abs/2107.05315); [code](https://github.com/weiyinwei/CLCRec)
- **ID vs. modality-based recommenders (Yuan et al., SIGIR 2023).** With expensive end-to-end training of the text or vision encoder, a pure content-based model (MoRec) is "already comparable to its IDRec counterpart … even for warm item recommendation". This challenges a decade of ID-embedding dominance. — [arXiv 2303.13835](https://arxiv.org/abs/2303.13835v4); [code](https://github.com/westlake-repl/IDvs.MoRec)
- A survey of deep meta-learning in recommendation describes MWUF as meta-learning "scaling and shifting functions for generating ID embeddings of cold-start items". It is a useful index for the MeLU and Meta-Embedding family. — [Deep Meta-learning in Recommendation Systems: A Survey](https://arxiv.org/pdf/2206.04415)

### Inferences
- Implication for card2vec: the AST/text encoder is the "content tower". DropoutNet/Heater-style training would be: during self-play, give each seen card a learned residual ID embedding, randomly drop it (replace it with zero or use the content embedding only) for a fraction of cards, and add a loss that pulls content(card) toward ID(card). Unseen cards then use content only, a regime the network has already practised in. At evaluation time the residual must be off, or the held-out set measures memorization.
- The Meta-Embedding/MWUF "simulate cold then warm" protocol maps directly onto "a new set comes out". Meta-train by holding out a set, generating its card embeddings from content, then letting a few self-play games fine-tune them.
- Yuan et al. 2023 is the strongest evidence that the content-only route does not have to lose much. The condition is that the encoder is trained end to end with the downstream objective, not frozen.

### Gaps
- I did not retrieve exact numbers for the cold-vs-warm gap in DropoutNet, Heater, Meta-Embedding or MWUF; only abstract-level claims.
- I did not fetch MeLU (Lee et al., KDD 2019) or the YouTube two-tower papers (Covington 2016; Yi et al. 2019, sampling-bias-corrected two-tower). They are standard references for content towers but are not verified here.

## Q2. Inductive vs. transductive embeddings (graphs; entity encoders in games/RL)

### Takeaway
Transductive embeddings (DeepWalk/node2vec, and per-card ID embeddings) cannot embed a new item without re-optimizing. They cannot be aligned across separate graphs at all, and they underperform an inductive feature-aggregating encoder even when given the extra test-time training. Game agents (AlphaStar) already use permutation-invariant transformer encoders over per-entity feature vectors. That is the natural slot for a card2vec vector.

### Cited Findings
- **GraphSAGE (Hamilton, Ying, Leskovec, NeurIPS 2017), micro-F1, Table 1:**
  - Citation: DeepWalk 0.565; DeepWalk+features 0.701; raw features 0.575; GraphSAGE-pool 0.798 unsupervised / 0.839 supervised.
  - Reddit: DeepWalk 0.324; DeepWalk+features 0.691; GraphSAGE-LSTM up to 0.954 supervised.
  - PPI (entirely unseen test graphs): DeepWalk could not be run, because embedding spaces of separate graphs are arbitrarily rotated relative to each other. Raw features 0.422; GraphSAGE-LSTM 0.612 supervised.
  - For unseen nodes, DeepWalk needed new random walks plus extra SGD on just those nodes. That is about 100 to 500 times slower at test time than GraphSAGE.
  - [ar5iv 1706.02216](https://ar5iv.arxiv.org/html/1706.02216); [arXiv](https://arxiv.org/abs/1706.02216)
- **AlphaStar's entity encoder.** Each unit is embedded with a linear layer, then a transformer runs over the set (3 layers, 2 heads, dim 128, up to 512 entities, masked padding). The outputs are per-entity embeddings for pointer-style selection heads, plus a mean-pooled summary. — [AlphaStar architecture notes (secondary)](https://xlnwel.github.io/blog/reinforcement%20learning/AlphaStar); [AlphaStar Unplugged](https://arxiv.org/pdf/2308.03526)

### Inferences
- A "card2vec" trained like word2vec or DeepWalk (co-occurrence in decks or games, one vector per card ID) is transductive by construction. Like DeepWalk on PPI, it cannot embed a new set's cards without new play data, and the vectors from separately trained runs are not aligned. To generalize, the co-occurrence or play signal should *supervise* an inductive encoder over the AST, not be the embedding itself.
- AlphaStar's pattern (per-entity features → transformer → per-entity outputs for pointer heads + pooled summary) is the architecture where swapping in content-derived card vectors makes the policy card-agnostic.

### Gaps
- I did not verify OpenAI Five's unit-encoding details (max-pool over units). My search returned nothing primary on it.

## Q3. Generalization to novel objects in RL and game AI (text-conditioned policies; new cards)

### Takeaway
Reading entity descriptions does let RL agents generalize to unseen combinations of dynamics. In RTFM the held-out win rate nearly matches the training win rate, but this depends heavily on architecture and curriculum, and the hardest settings remain far from solved. The most directly relevant CCG result is Bertram et al. 2024 on MTG drafting. Content representations transfer to unseen sets far better than random IDs. Their best unseen-set number comes from 17Lands *meta statistics* (which leak human play), and pure content features reached only about 34% top-1 on unseen sets, against 68% in-distribution.

### Cited Findings
- **RTFM (Zhong, Rocktäschel, Grefenstette, ICLR 2020).** No monster-team-modifier-element assignment is shared between train and eval. There are over 2M environments without language templates and 200M with them. Simplest variant, win rate (train / eval 6×6 / eval 10×10):
  - conv: 24 / 25 / 13
  - FiLM: 49 / 49 / 32
  - txt2π ablations (no task attention, no visual attention, no text modulation): all about 49 / 49 / 35–40
  - full txt2π: 84±21 / 83±21 / 66±22

  On full RTFM with curriculum, a model trained on 6×6 scores 65±17 on train vs 55±22 on eval. Trained on 10×10 it scores 61±18 vs 43±13. Without curriculum, adding one extra complexity at a time dropped win rates to roughly 23–45%. Humans "consistently solve" RTFM. — [ar5iv 1910.08210](https://ar5iv.labs.arxiv.org/html/1910.08210); [arXiv](https://arxiv.org/abs/1910.08210v6)
- **MESSENGER / EMMA (Hanjie, Zhong, Narasimhan, ICML 2021).** Entity-conditioned attention over manual sentences, trained from reward alone. On unseen games with new dynamics it reaches about 40% higher win rates than baselines, but only about 10% on the hardest stage. It grounds text to entity symbols better than it grounds text to movement dynamics. — [arXiv 2101.07393](https://arxiv.org/abs/2101.07393v2); [PMLR](https://proceedings.mlr.press/v139/hanjie21a.html)
- **Bertram, Fürnkranz, Müller 2024, "Learning With Generalised Card Representations for MTG" (IEEE CoG 2024 per the author page).** About 100M picks across 14 sets (17Lands plus DraftSim M19). Top-1 pick accuracy, trained on NEO only:

  | Representation | NEO test | Unseen sets |
  |---|---|---|
  | one-hot | 67.80 | n/a |
  | random 1024-d | 67.87 | 23.79 |
  | image AE 1024 | 68.09 | 31.10 |
  | Features (attributes + Sentence-BERT card text) | 67.76 | 33.57 |
  | Meta (16 17Lands stats such as win rate and pick rate) | 64.73 | 42.14 |
  | Features+Meta+Image | 68.00 | 42.87 |

  Holding out BRO and pre-training on all other sets gives 55.44% on BRO. Fine-tuning on BRO gives 62.27%, but accuracy on seen sets drops. In-distribution, "the particular choice of … representation has little effect". The paper does not discuss LLM or sentence-encoder pretraining leakage. — [arXiv 2407.05879](https://arxiv.org/html/2407.05879v1); [CoG24 PDF](https://webdocs.cs.ualberta.ca/~mmueller/ps/2024/COG24_Magic_Drafting.pdf)
- **Cardsformer (ECAI 2023), Hearthstone.** The agent uses card descriptions as language input. The authors report it outperforms prior methods on both trained and untrained cards; I did not retrieve exact figures. A later AAMAS 2025 paper fine-tunes T5 on Hearthstone card and deck data and tests decks with up to 50% unseen cards. In that paper, Cardsformer's win rates against tree-search AI levels 0, 1 and 2 are 82%, 68% and 48%. — [Cardsformer (IOS Press)](https://ebooks.iospress.nl/pdf/doi/10.3233/FAIA230581); [AAMAS 2025](https://aamas.csc.liv.ac.uk/Proceedings/aamas2025/pdfs/p2795.pdf)
- **Kirk, Zhang, Grefenstette, Rocktäschel, "A Survey of Zero-shot Generalisation in Deep RL" (JAIR 76, 2023).** Gives a formalism for train/test context distributions, a catalogue of benchmarks and a methods review. It recommends benchmarks in under-explored settings. It is the reference for framing "new set = new context distribution". — [JAIR](https://jair.org/index.php/jair/article/view/14174); [arXiv 2111.09794](https://arxiv.org/abs/2111.09794)
- A community "hearthstone-card2vec" project aims to learn card embeddings from the game engine itself. It is unpublished and unverified. — [GitHub](https://github.com/peter1591/hearthstone-card2vec)

### Inferences
- Bertram's numbers put the user's result in context. Content-only representations recover roughly 10 percentage points over random on unseen sets (33.6 vs 23.8), but lose about 34 points vs in-distribution. Adding outcome statistics adds another 8–9 points. The user's 0.46 vs 0.65 Spearman gap (text model vs human pick order) is consistent with this. It also suggests that self-play-derived "meta" statistics (e.g. play-derived win rates per card) could fill the role 17Lands meta features played, without human data.
- In RTFM, every ablation of txt2π collapsed to the FiLM level. That suggests *how* the card representation interacts with the game state (cross-attention between card and board) matters as much as the card encoding itself.
- Curriculum was essential in RTFM. For card2vec this argues for starting self-play on simple card pools and growing toward cube.

### Gaps
- I found no published result of a purely self-play-trained (no human data) CCG agent being evaluated on unseen cards with a quantitative gap. Cardsformer's exact unseen-card numbers were not retrieved.

## Q4. Evaluation practices for learned embeddings (probes, NN checks, held-out groups, leakage, small-sample statistics)

### Takeaway
Evaluate with leave-one-group-out splits, where each set is a group. Deduplicate near-identical items across splits; reprints and functional reprints are MTG's equivalent of code duplicates, which inflated metrics by up to 100% in code ML. Report confidence intervals: with about 250 cards per set, a single-set Spearman has a 95% CI of roughly ±0.1–0.12. Linear probes need a random-init baseline, because baselines can look "deceptively effective".

### Cited Findings
- **Code duplication (Allamanis, Onward! 2019).** Metrics on duplicated corpora were inflated by up to 100% relative to deduplicated test data; later arXiv versions phrase it as users seeing up to 50% worse performance than reported. The paper supplies near-duplicate detection tools and best practices. — [arXiv 1812.06469](https://arxiv.org/abs/1812.06469v4); [MSR](https://www.microsoft.com/en-us/research/?p=742468)
- **Leakage taxonomy (Kapoor & Narayanan, Patterns 2023).** Eight leakage types, found in at least 294 papers across 17 fields. The authors propose "model info sheets" to check for each type. In a civil-war case study, fixing leakage removed complex models' advantage over logistic regression. — [PMC](https://pmc.ncbi.nlm.nih.gov/articles/PMC10499856); [arXiv 2207.07048](https://arxiv.org/abs/2207.07048v1); [project](https://reproducible.cs.princeton.edu/)
- **Probing baselines (Karvonen 2024, chess LLM probes).** Linear probes recovered board state from a 50M-parameter chess GPT. For an Elo probe the error was 150 Elo, against 215 for a random-init model. The author notes that random-init baselines can look "deceptively effective", so probes must be compared against them. — [blog](https://adamkarvonen.github.io/machine_learning/2024/01/03/chess-world-models.html); [arXiv 2403.15498](https://arxiv.org/abs/2403.15498v2)
- **Spearman CIs (Bonett & Wright, Psychometrika 2000).** Fisher-z interval with an improved Spearman variance, SE(z) ≈ sqrt((1 + ρ²/2)/(n − 3)), plus a two-stage sample-size formula. The R implementation `statpsych::size.ci.spear(.05, .362, .25)` returns n = 200 for a CI of total width 0.25. (The extracted formula text was garbled; verify it against the paper.) — [Springer DOI](https://link.springer.com/doi/10.1007/BF02294183); [statpsych docs](https://search.r-project.org/CRAN/refmans/statpsych/html/size.ci.spear.html)
- Bertram et al. report the 'new set' protocol as both leave-one-set-out pre-training and train-on-one, test-on-all-others. They note meta statistics are unavailable for genuinely new sets. — [arXiv 2407.05879](https://arxiv.org/html/2407.05879v1)

### Inferences
- **Per-set CI, my calculation with the Bonett–Wright SE.** Take ρ = 0.46 and n ≈ 250 cards: SE(z) ≈ sqrt(1.106/247) ≈ 0.067, so the 95% CI is about 0.36–0.55. A single-set difference of less than about 0.1 between two encoders is not significant. Across 37 sets, use a paired comparison on per-set differences (Wilcoxon signed-rank, or a bootstrap over sets) rather than comparing medians. Better still, use a hierarchical bootstrap that resamples sets, then cards within sets.
- **MTG-specific leakage checklist:**
  1. Reprints across sets: dedupe by oracle text, or evaluate only on cards whose oracle ID is absent from training.
  2. Functional reprints and near-duplicates (same AST up to name and numbers): cluster by normalized AST and keep each cluster on one side of the split.
  3. Card names and set codes, which leak identity into a text or LLM encoder.
  4. Set-level rate normalization: 17Lands win rates are relative within a set, so cross-set training targets need per-set centering.
  5. Hyperparameter selection on the held-out sets; use nested or inner CV by groups, as text_fit17l already does.
- **Suggested embedding sanity suite:**
  - Nearest neighbours of known functional reprints (e.g. Shock-type burn across sets) should be mutual nearest neighbours.
  - Linear probes for mana value, colour, keyword presence and creature P/T, each against a random-init encoder baseline.
  - Probes for play-derived value against an ID-embedding upper bound.
  - Downstream evaluation (self-play win rate of an agent using the embedding on a held-out set) as the final arbiter.

### Gaps
- I found no source specifically quantifying reprint leakage in MTG ML papers. I did not fetch a primary source on hierarchical or cluster bootstrap for grouped evaluation; that is standard statistics, but uncited here.

## Q5. Pretrained LLM embeddings as a human-knowledge "leak"

### Takeaway
There is direct evidence that frontier LLMs carry MTG strategic knowledge from web text. GPT-4o zero-shot drafts at 43% top-1 from card *names alone*, and is worse with full text. So a pretrained-LM encoder would bring human strategy knowledge into the "clean" arm. A small encoder trained from scratch on phase's ASTs (no names) avoids this.

### Cited Findings
- **UrzaGPT (Bertram, arXiv Aug 2025).** 17Lands NEO data (5.1M picks; 1M used for training, 10k test). Top-1 pick accuracy:
  - random: 22.1%
  - GPT-4o zero-shot, names only: 43%
  - GPT-4o zero-shot, full card text: 38%
  - small untuned 7–8B models: often illegal picks
  - LoRA-tuned Llama-3-8B: 66.2%
  - Mistral-7B: 64.3%
  - domain-specific contrastive model: 68%

  The author infers that "only using card names provides enough information", and that GPT-4o "seem[s] to have been trained on Magic: The Gathering data". GPT-4o described the card "Banishing Slash" accurately; Llama-3-8B did not recognize it. — [arXiv 2508.08382](https://arxiv.org/html/2508.08382v1)
- **Chess.** gpt-3.5-turbo-instruct has been described as playing at about 1800 Elo (a blog claim, not a controlled measurement). Small GPTs trained on human games form linear board-state representations. — [Karvonen blog](https://adamkarvonen.github.io/machine_learning/2024/01/03/chess-world-models.html); [arXiv 2403.15498](https://arxiv.org/abs/2403.15498v2)
- Bertram et al. 2024 used a Sentence-BERT text embedding of card text and did not examine whether pretraining exposed that encoder to MTG strategy content. — [arXiv 2407.05879](https://arxiv.org/html/2407.05879v1)

### Inferences
- The fact that names beat full text for GPT-4o shows the knowledge is attached to *card identity*, i.e. memorized evaluations. That is exactly the leak to avoid. Name-stripping is necessary for any LM-based arm, but it is not sufficient: distinctive oracle text can also identify a card. An "LLM arm" would be a useful upper-bound or contrast arm, not a clean one.
- One leak test: train a linear probe from frozen pretrained-LM embeddings (no game training) to 17Lands win rate. If it beats the from-scratch AST encoder's probe, the LM carries human evaluation signal.

### Gaps
- I found no study that measures sentence-encoder (rather than chat-LLM) knowledge of MTG card strength. No Hearthstone LLM card-evaluation study was retrieved.
