# Tree / program-like input encoders and self-supervised objectives (for card2vec)

Scope: architectures for embedding ASTs, pretraining objectives, co-occurrence objectives that train a content encoder, numeric embeddings, and compositional-generalization evidence. Setting: ~36k card ASTs from phase-rs, numeric arguments matter, a few million params, Mac GPU, no human gameplay data.

Note on sourcing: items marked (verified) were checked via search/fetch this session. Items marked (primary, from prior knowledge) cite the primary paper URL but their details were not re-fetched this session; the report writer should treat their numbers as lower-confidence.

## Q1. Architectures for ASTs/trees, and which work best at small scale

### Takeaway
The best-controlled comparison (Chirkova & Troshin 2021) found that a plain Transformer over the linearized AST with *sequential relative attention* beat tree positional encodings, tree relative attention and GGNN hybrids on 3 of 4 tasks, and was the cheapest. Graph/relational *biases* inside attention (GREAT) help over pure GGNN or pure Transformer. For card2vec, the strongest default is: linearize the AST (pre-order with explicit open/close or depth tokens), small Transformer with relative position plus an optional tree-relation attention bias. Tree-LSTM/TBCNN are viable at small data but are slower and have no clear accuracy edge.

### Cited Findings
- Chirkova & Troshin, "Empirical Study of Transformers for Source Code" (ESEC/FSE 2021) re-implemented syntax-capturing Transformer variants in one framework over code completion, function naming and variable misuse (verified) — [arXiv 2010.07987](https://arxiv.org/abs/2010.07987)
  - Sequential relative attention over the linearized AST performed best in 3 of 4 tasks and is the fastest/least storage-hungry; tree relative attention won only type prediction in completion; tree positional encodings and sequential positional embeddings never got a top score; GGNN Sandwich was competitive on variable misuse but ~7.2 h/epoch vs 2.7 h for sequential relative attention (verified) — [ar5iv 2010.07987](https://ar5iv.labs.arxiv.org/html/2010.07987)
  - Combinations (sequential relative + tree relative / + GGNN) gave only small, inconsistent gains (verified) — same source
  - In an "anonymized" setting (identifiers replaced with placeholders) the Transformer still made meaningful predictions from syntax alone; ablating node types or structure hurts substantially (verified) — same source. Relevant because card ASTs are almost all syntax/type tokens with few free identifiers.
  - Scale: 186K–523K functions per task, 6-layer d=512 Transformer (verified) — same source. This is 5–15x the card corpus and a model well above "a few million params".
- Shiv & Quirk, "Novel positional encodings to enable tree-based transformers" (NeurIPS 2019): replaces sinusoidal positions with a stack-like encoding of the root-to-node path; beat seq2seq Transformers and tree-LSTMs on tree-to-tree program translation and seq-to-tree semantic parsing, incl. a reported 22% absolute gain on JavaScript→CoffeeScript (verified) — [NeurIPS 2019](https://papers.nips.cc/paper/2019/hash/6e0917469214d8fbd8c517dcdc6b8dcf-Abstract.html); [MSR page](https://www.microsoft.com/en-us/research/publication/novel-positional-encodings-to-enable-tree-based-transformers/). But in Chirkova & Troshin's controlled comparison tree positional encodings never won a task (verified) — [ar5iv 2010.07987](https://ar5iv.labs.arxiv.org/html/2010.07987).
- Hellendoorn et al., "Global Relational Models of Source Code" (ICLR 2020): proposes Graph Sandwiches (GGNN layers interleaved with sequence layers) and GREAT (Transformer attention biased by graph edge types); hybrids improved 10–15% over a GGNN that was already 20% over prior SOTA on variable misuse, training faster with fewer params; authors answer "no" to a fundamental local-structured vs global-unstructured dichotomy (verified) — [Google Research](https://research.google/pubs/global-relational-models-of-source-code/); [ICLR 2020](https://iclr.cc/virtual/2020/poster/1945)
- Allamanis, Brockschmidt, Khademi, "Learning to Represent Programs with Graphs" (ICLR 2018): GGNN over AST + data-flow edges for VarMisuse/VarNaming (primary, from prior knowledge) — [arXiv 1711.00740](https://arxiv.org/abs/1711.00740)
- code2vec (Alon et al., POPL 2019): bag of AST leaf-to-leaf paths, attention-pooled into one vector; trained on ~14M Java methods (primary, from prior knowledge) — [arXiv 1803.09473](https://arxiv.org/abs/1803.09473). code2seq (ICLR 2019) encodes each path with an LSTM and decodes sequences (primary, from prior knowledge) — [arXiv 1808.01400](https://arxiv.org/abs/1808.01400). Path-based methods were designed for corpora of millions of methods; card ASTs are small (tens of nodes), so path enumeration is cheap but the path vocabulary will be sparse at 36k cards.
- Tree-LSTM (Tai, Socher, Manning, ACL 2015): child-sum and N-ary Tree-LSTMs; evaluated on SST sentiment and SICK relatedness, both ~10k-example datasets — evidence that tree recursion works at small data (primary, from prior knowledge) — [arXiv 1503.00075](https://arxiv.org/abs/1503.00075)
- TBCNN (Mou et al., AAAI 2016): convolution over AST windows with "continuous binary tree" weights, dynamic pooling; program classification on a 104-class OJ dataset (~52k programs) (primary, from prior knowledge) — [arXiv 1409.5718](https://arxiv.org/abs/1409.5718)
- InferCode (Bui, Yu, Jiang, ICSE 2021) uses TBCNN as the AST encoder and reports beating code2vec, code2seq and ASTNN on most downstream tasks after self-supervised pretraining (verified) — [arXiv 2012.07023](https://arxiv.org/abs/2012.07023)
- AST linearization in pretrained code models: SPT-Code (ICSE 2022) feeds a linearized AST sequence alongside code tokens; UniXcoder (ACL 2022) maps the AST to a one-to-one sequence with special non-terminal markers so a standard Transformer consumes it (primary, from prior knowledge) — [SPT-Code arXiv 2201.01549](https://arxiv.org/abs/2201.01549); [UniXcoder arXiv 2203.03850](https://arxiv.org/abs/2203.03850)
- Code Transformer (Zügner et al., ICLR 2021) adds multiple AST-distance relations (shortest path, ancestor, sibling) as relative attention terms, language-agnostic (primary, from prior knowledge) — [arXiv 2103.11318](https://arxiv.org/abs/2103.11318)
- DeepSets (Zaheer et al., NeurIPS 2017): permutation-invariant sum-decomposition rho(sum phi(x)), the standard template for unordered collections (primary, from prior knowledge) — [arXiv 1703.06114](https://arxiv.org/abs/1703.06114)

### Inferences
- Card ASTs are shallow (depth ~3–8) and short (tens to low hundreds of nodes). In this regime a linearized Transformer sees the whole tree anyway; explicit tree structure mostly matters as a *bias* (relative attention by tree distance / parent-child edges, GREAT-style), which is cheap to add.
- Hybrid recommendation: encode each ability (trigger, static, activated, spell effect) as its own linearized subtree with a small Transformer, then pool the card's abilities with a DeepSets/attention pool (abilities are an unordered set), and concatenate fixed fields (mana cost, types, P/T, keywords) as tokens or side features. This mirrors the AST structure without needing a tree-RNN.
- Tree-LSTM is a reasonable small-data baseline (cheap to implement, worked on ~10k-example sets), but recursion is slow to batch on a GPU; a child-sum Tree-LSTM over ~36k small trees is still trivially affordable on a Mac.
- Linearization has a key advantage for this project: the same tokenizer/encoder extends to any future engine node type or unseen ability by adding vocabulary, and to oracle text if a joint text model is added later.

### Gaps
- No found study compares tree vs linearized-Transformer encoders at ~36k examples specifically; all controlled comparisons use 100k+ programs.
- No found published work encoding a game's card-rules AST (MTG, Hearthstone) with these architectures; covered (if at all) by other researchers.

## Q2. Pretraining objectives (masked, attribute, contrastive, denoising, text–structure alignment)

### Takeaway
Three families are directly usable without human data: (a) masked node/subtree prediction on the AST (CodeBERT/GraphCodeBERT-style MLM, InferCode subtree prediction); (b) predicting free labels from the encoding (mana value, colours, types, P/T, rarity); (c) contrastive alignment of AST embedding with an embedding of the card's oracle text (CLIP / code–docstring style). Contrastive learning with hand-built augmentations (ContraCode, GraphCL) is effective only when augmentations are truly semantics-preserving; for card ASTs most edits change the card's power, so augmentations must be chosen carefully.

### Cited Findings
- InferCode: encode the whole AST to one vector, then predict which subtrees occur in it (subtrees as "words", AST as "document", Doc2vec analogy); no human labels; beats code2vec/code2seq/ASTNN on most downstream tasks (verified) — [arXiv 2012.07023](https://arxiv.org/abs/2012.07023); [ar5iv](https://ar5iv.labs.arxiv.org/html/2012.07023)
- GraphCodeBERT (ICLR 2021): MLM plus two structure objectives — data-flow edge prediction (mask edges between sampled nodes, predict whether connected) and node alignment (predict edges between code tokens and data-flow nodes); pretrained on 2.3M CodeSearchNet functions (verified) — [arXiv 2009.08366](https://arxiv.org/abs/2009.08366)
- CodeBERT (2020): MLM + replaced-token detection on bimodal code/NL pairs (primary, from prior knowledge) — [arXiv 2002.08155](https://arxiv.org/abs/2002.08155)
- ContraCode (Jain et al., EMNLP 2021): contrastive pretraining where positives are semantics-preserving compiler transforms (dead-code elimination, obfuscation, constant folding); 1.8M JS methods; up to +8% F1 summarization, +13% top-1 type inference, +39% AUROC adversarial clone detection vs RoBERTa; notes reconstruction-based RoBERTa is sensitive to semantics-preserving edits (verified) — [arXiv 2007.04973](https://arxiv.org/abs/2007.04973)
- Corder (Bui et al., SIGIR 2021): contrastive learning on code via semantics-preserving transformations, same group as InferCode (primary, from prior knowledge) — [arXiv 2009.02731](https://arxiv.org/abs/2009.02731)
- GraphCL (You et al., NeurIPS 2020): four graph augmentations (node dropping, edge perturbation, attribute masking, subgraph); reviewers summarize that the best augmentation depends on the domain (social vs molecular graphs) (verified) — [arXiv 2010.13902](https://arxiv.org/abs/2010.13902); [NeurIPS reviews](https://papers.nips.cc/paper_files/paper/2020/file/3fe230348e9a12c13120749e3f9fa4cd-Review.html)
- UniXcoder (ACL 2022) uses multi-modal contrastive learning between code/AST and comments; CLIP (Radford et al. 2021) is the generic dual-encoder contrastive template (primary, from prior knowledge) — [arXiv 2203.03850](https://arxiv.org/abs/2203.03850); [arXiv 2103.00020](https://arxiv.org/abs/2103.00020)
- SimCLR (Chen et al., ICML 2020): InfoNCE with large batches and strong augmentations (primary, from prior knowledge) — [arXiv 2002.05709](https://arxiv.org/abs/2002.05709)

### Inferences
- Cheapest high-value objective here: **masked node prediction on the linearized AST** where masked targets include numeric arguments (predict the "2" in DealDamage(2)) and enum leaves (target type). This forces the encoder to model which effects pair with which costs/targets.
- **InferCode-style subtree bag prediction** is a natural fit: the label set is "which ability/effect subtrees does this card contain", available for all 36k cards, and it trains a pooled card vector (exactly what card2vec needs) rather than per-token states.
- **Attribute heads** (mana value, colour identity, types, P/T, rarity) act as auxiliary losses. Caution: if mana value is both an input field and a target, mask it in the input for that head (otherwise trivial). Predicting mana value from the rules tree is a genuine "how strong is this text" signal.
- **AST ↔ oracle-text contrastive alignment**: 36k pairs is small for CLIP from scratch, but a frozen pretrained sentence encoder on the text side (only the AST tower trained) makes it feasible and imports linguistic similarity ("deal 2 damage" ~ "deal 3 damage"). Same-card positives, in-batch negatives.
- **Augmentation-based contrastive** must avoid power-changing edits. Plausible semantics-preserving augmentations for cards: reordering commutative ability lists, renaming the card, re-expressing equivalent engine forms. Numeric perturbations are *not* invariances — they should be prediction targets, not augmentations (ContraCode's lesson that the views must be equivalent).

### Gaps
- No direct evidence on which objective works best at 36k-tree scale; ContraCode/GraphCodeBERT/InferCode all pretrain on ~1–2M+ examples.
- Did not verify GraphCL's per-augmentation numbers for molecules (whether some augmentations hurt).

## Q3. Co-occurrence objectives (word2vec, item2vec, prod2vec, meta-prod2vec, StarSpace) and making them train a content encoder

### Takeaway
Treat each self-play deck (or draft pool) as a "sentence" of cards and train skip-gram with negative sampling, but replace the per-card ID embedding table with the AST encoder's output (a "content tower"). Precedents: Meta-Prod2Vec (side information regularizes item vectors, helps cold start), StarSpace (entities are bags of features, embedding = sum of feature embeddings), and van den Oord et al. 2013 (train a content network to regress collaborative-filtering vectors so new items can be placed).

### Cited Findings
- word2vec skip-gram with negative sampling (Mikolov et al., NeurIPS 2013) (primary, from prior knowledge) — [arXiv 1310.4546](https://arxiv.org/abs/1310.4546)
- item2vec (Barkan & Koenigstein, 2016): skip-gram over sets (no order; all pairs within a basket are context) for item similarity (primary, from prior knowledge) — [arXiv 1603.04259](https://arxiv.org/abs/1603.04259)
- Meta-Prod2Vec (Vasile, Smirnova, Conneau, RecSys 2016): extends Prod2Vec by injecting item metadata (categories, brands, text, tags) as side information that regularizes item embeddings; motivated by cold start for items with few interactions; better on an open music dataset (verified) — [arXiv 1607.07326](https://arxiv.org/abs/1607.07326); [Criteo AI Lab](https://ailab.criteo.com/meta-prod2vec-product-embeddings-using-side-information-recommendation/)
- StarSpace (Wu et al., AAAI 2018): entities are bags of discrete features from a fixed dictionary; one model covers content-based recommendation, graph embedding and text embeddings (verified) — [arXiv 1709.03856](https://arxiv.org/abs/1709.03856)
- Deep content-based music recommendation (van den Oord, Dieleman, Schrauwen, NeurIPS 2013): a CNN predicts CF latent factors from audio when usage data is missing; ~380k songs from MSD; notes a semantic gap between content and preference (verified) — [NeurIPS 2013](https://papers.nips.cc/paper/5004-deep-content-based-music-recommendation)

### Inferences
- Two designs to make co-occurrence train the encoder rather than an ID table:
  1. **End-to-end two-tower skip-gram**: e(card) = Encoder(AST). Loss = sigmoid(e(a)·c(b)) for co-occurring pairs in a self-play deck vs negatives sampled by frequency. The context side can be the same encoder (tied) or a separate small ID table used only for training. Unseen cards get e() from their AST alone. This is StarSpace with features = AST tokens, generalized to a neural encoder.
  2. **Two-stage distillation** (van den Oord 2013 style): first learn plain item2vec ID vectors from self-play decks, then train the AST encoder to regress them (MSE/cosine). Simpler, but the target vectors for rarely played cards are noisy.
- Meta-Prod2Vec suggests a middle ground: keep a per-card ID residual added to the content embedding, with strong L2 so cards with little co-occurrence fall back to content. At inference for unseen cards use content only (also, randomly drop the ID residual during training, DropoutNet-style, so the content path is trained to stand alone — DropoutNet not verified this session).
- Caveat specific to this project: self-play decks are produced by the project's own agents, so co-occurrence encodes *those agents'* preferences (including mistakes and colour structure). Colour/mana co-occurrence will dominate unless sampled negatives are matched on colour (e.g., draw negatives from the same colour pair) so the signal is about synergy, not colour identity.

### Gaps
- No found published work on card-game deck co-occurrence embeddings with a content encoder in the loop (may be covered by another researcher's scope).

## Q4. Numeric embeddings and extrapolation to unseen magnitudes

### Takeaway
Learned per-number tokens do not extrapolate (Wallace et al. 2019). Options that do better: xVal (one token whose embedding is scaled by the value — continuous by construction), periodic/PLR embeddings (Gorishniy 2022 — strong in-range, but periodic features do not obviously extrapolate), and digit-level tokens with digit-position embeddings (Abacus, which length-generalizes ~6x in arithmetic). For MTG numbers (mostly 0–20, occasionally X/large), use value-scaled embedding (xVal-style, on a log or clipped scale) concatenated with a categorical token for small integers, plus a flag for variable quantities (X, "number of creatures you control").

### Cited Findings
- Wallace et al., "Do NLP Models Know Numbers?" (EMNLP 2019): GloVe/word2vec encode magnitude well up to ~1,000; character-level embeddings (ELMo) most precise, BERT subwords less so; probes fail to extrapolate to numbers outside the training range (verified) — [arXiv 1909.07940](https://arxiv.org/abs/1909.07940); [ACL Anthology](https://aclanthology.org/D19-1534/)
- xVal (Golkar et al., 2023; NeurIPS 2023 AI4Science workshop): every real number is a single [NUM] token whose embedding is scaled by the value; model is end-to-end continuous from input to output numbers; claimed better out-of-distribution *interpolation* and token efficiency than text-based schemes (verified; extrapolation results specifically not confirmed) — [arXiv 2310.02989](https://arxiv.org/abs/2310.02989)
- Gorishniy, Rubachev, Babenko, "On Embeddings for Numerical Features in Tabular Deep Learning" (NeurIPS 2022): piecewise-linear encoding (PLE) and periodic embeddings (PLR = ReLU∘Linear∘Periodic); embedding numbers helps many backbones, and with them MLPs match attention models (verified) — [arXiv 2203.05556](https://arxiv.org/abs/2203.05556); [code](https://github.com/Yura52/tabular-dl-num-embeddings)
- NumBERT (Zhang et al., Findings of EMNLP 2020, "Do Language Embeddings Capture Scales?"): replacing numbers with scientific notation in pretraining improves scale prediction (primary, from prior knowledge) — [arXiv 2010.05345](https://arxiv.org/abs/2010.05345)
- Thawani et al., "Representing Numbers in NLP: a Survey and a Vision" (NAACL 2021): taxonomy of seven numeracy subtasks; reviews 18 number encoders/decoders (verified) — [arXiv 2103.13136](https://arxiv.org/abs/2103.13136)
- McLeish et al., "Transformers Can Do Arithmetic with the Right Embeddings" (2024): Abacus embeddings (digit position within a number) let models trained on up-to-20-digit operands solve problems with ~6x as many digits (prior SOTA 2.5x) (verified) — [arXiv 2405.17399](https://arxiv.org/abs/2405.17399)

### Inferences
- Card numbers are small integers with semantic thresholds (1 vs 2 toughness matters a lot; 7 vs 8 barely). A **categorical token per small integer (0–10)** captures thresholds; a **value-scaled channel** (xVal-style, e.g. value or log(1+value)) gives a monotone direction for extrapolation to unseen larger values. Summing both is cheap.
- Pure periodic/PLE embeddings are tuned for in-range tabular features; for values beyond training range, piecewise-linear encodings saturate at the last bin, so they will not extrapolate — inference from the encoding definition, not a cited result.
- Make "the number is variable" (X, count of permanents) a separate node type rather than a number, since the engine AST already distinguishes Fixed vs computed amounts.
- Test explicitly: hold out cards with the largest values of a field (e.g. damage ≥ 6) and check that embeddings order monotonically — the Wallace probe result says this is where learned-token schemes break.

### Gaps
- No verified evidence that xVal extrapolates (as opposed to interpolates) beyond training range; the paper's claims found this session are about interpolation.
- Did not fetch FoNE (Fourier number embeddings, 2025) or DICE; omitted.

## Q5. Compositional generalization: do tree models generalize to novel combinations better than sequence models?

### Takeaway
On structural splits (novel nesting/recursion) of COGS, vanilla seq2seq Transformers score near 0% while tree-structured parsers do very well; but properly configured Transformers (relative positions, copy decoders, weight sharing) close much of the lexical gap, and a 2025 preprint argues tree structure is not strictly required. For card ASTs, the relevant generalization is mostly *lexical/recombination* (known effects in new combinations, new numbers), which configured Transformers handle; structural depth generalization favours tree biases.

### Cited Findings
- COGS (Kim & Linzen, EMNLP 2020): LSTMs and Transformers reach at most ~35% overall on the generalization set; structural splits hardest (verified) — [arXiv 2010.05465](https://arxiv.org/abs/2010.05465)
- Weißenhorn et al. (2022): compositional (tree) parsers achieve excellent accuracy on COGS structural generalization types while all known seq2seq models are near zero (verified via search snippet) — [arXiv 2202.11937](https://arxiv.org/abs/2202.11937)
- Yao & Koller (2022): parsers that explicitly model syntax trees learn structural generalization easily on COGS; BART performs poorly (verified via search snippet) — [arXiv 2210.13050](https://arxiv.org/abs/2210.13050)
- Ontañón et al., "Making Transformers Solve Compositional Tasks" (ACL 2022): position-encoding type, copy decoders, model size, weight sharing and intermediate representations matter; configured Transformers generalize compositionally much better than previously reported, SOTA on COGS and PCFG (verified) — [arXiv 2108.04378](https://arxiv.org/abs/2108.04378)
- Contrary preprint (Bruns, 2025): flat RASP programs reach near-perfect COGS structural splits, arguing hierarchical/tree solutions are not required; baseline errors attributed to "attraction" errors (verified; preprint, peer review not confirmed) — [arXiv 2504.15349](https://arxiv.org/abs/2504.15349)
- Qiu-style multiset tagging + latent permutation (Lindemann et al., 2023) beats other non-tree models but not tree models (verified via search snippet) — [arXiv 2305.16954](https://arxiv.org/abs/2305.16954)
- SCAN (Lake & Baroni, ICML 2018) is the original seq2seq compositional benchmark (primary, from prior knowledge) — [arXiv 1711.00350](https://arxiv.org/abs/1711.00350)

### Inferences
- These benchmarks are about *generation* (seq2seq parsing). card2vec is an *encoder*; the transferable lesson is that inductive biases toward structure (relative positions, tree-distance attention bias) help generalization to new combinations, and that absolute positional embeddings are the weakest choice — consistent with Chirkova & Troshin's finding that sequential relative attention beats absolute positions.
- Evaluate card2vec compositionally: leave-one-set-out (already on the user's roadmap) and "held-out combination" splits (e.g., hold out all cards combining trigger T with effect E, check their embeddings are near what the model predicts from parts).

### Gaps
- No found study of compositional generalization for *encoders* (embedding quality) over trees vs sequences; evidence is all seq2seq semantic parsing.
