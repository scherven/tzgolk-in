---
id: 2026-12-19-mtg-card2vec-research
title: card2vec prior-work research (card encoders, tree encoders, cold start) and its gap follow-up
area: mtg
kind: analysis
status: done
started: 2026-12-19 12:34
ended: 2026-12-19 16:06
machine: mac
asked_by: user
recorded: reconstructed (committed reports + session 4a81ad7f transcript; see Sources)
related: [2026-12-19-mtg-card2vec-a1, 2026-12-20-mtg-card2vec-b1, 2026-12-19-mtg-text-fit-17l]
---

## Question
Is there published work on learning card vectors from card rules text (or a parsed form of it), and what design and evaluation should our own
"card2vec" use? The user wanted the eventual card model to read the actual card text: "it helps us to extend to unseen abilities, and arbitrary
cards and formats like cube" (2026-12-19 12:24 local), then "could we have our own model? Like word2vec or something but card2vec? What styles
of training or embedding would work well for that" and "Research this" (12:26, 12:34). Decided the design of the first card2vec trial.

## Setup
- Method: deep-research skill (coordinator + research subagents, web sources), then a second background pass reading the full DraftFM and
  Cardsformer papers and looking for any text-vs-structure comparison.
- No code ran beyond web search/fetch.
- Outputs: `mtg/research/reports/Card2vec encoder prior work.md` with notes in `mtg/research/research_notes/Card2vec encoder prior work/`
  (commit `3359bd7`), and `mtg/research/reports/Card2vec gap followup.md` (+ notes, commit `3f1f627`).

## Decision rule
none set (a literature review).

## Results
- Nobody had published a Magic card encoder trained from parsed rules; every published Magic card representation was trained on human picks.
- Magic draft bots: ~50–60% top-1 agreement with humans on unseen sets vs ~68–69% on training sets (DraftFM: 391 hand features + a
  pretrained text embedding, 149.5M human picks; its "held-out" sets were also used for model selection, reprints not controlled).
- Pretrained LLMs carry memorised human evaluations (GPT-4o drafted better from names, 43%, than from full text, 38%), so they are excluded
  from any no-human-data arm.
- Cardsformer (Hearthstone): learns what a card does by predicting game-state change from 10k random-play games; card stats randomised each
  game to force reading the text; win rate vs the 2020 winner falls from 78% (no unseen cards) to 48% (30 unseen). Authors report a
  from-scratch word embedding did "much worse" than a pretrained LM.
- No study compares text vs parsed-structure encoders directly; nearest analogues favour structure when there is no big pretrained model.
- Recommended design (adopted): small transformer over flattened per-ability trees from phase's `card-data.json`, numbers as token + scaled
  value, objectives in order: masked tree, predict cost/colour/type/P/T, predict game effect from phase play-outs, self-play deck
  co-occurrence, fine-tune inside the nets; evaluate leave-one-set-out with reprints kept on one side; per-card memory with dropout.

## Verdict
Gave the plan for trial a1 (masked tree + attribute heads, no human data, scored leave-one-set-out on 17Lands as a yardstick only). The
literature claim "structure can stand in for a pretrained text model" was untested at the time; a1/b1 later showed the structure-only
objectives learn *what* a card is, not *how good*.

## Next
- [2026-12-19-mtg-card2vec-a1](../2026-12-19-mtg-card2vec-a1/README.md) ran the recommended first two objectives.
- The game-effect (Cardsformer-style) objective and in-net fine-tuning were never run (needs a Rust state-snapshot exporter, ~1 day).
- Do not use pretrained LLM text embeddings in any arm meant to be free of human data.

## Sources
- Certain: the two committed reports and their commits (`3359bd7`, `3f1f627`, both 2026-12-19).
- User quotes and timing: session transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`, user messages at 17:24–17:34 UTC and assistant
  summaries at 17:41 and 21:06 UTC (local = UTC−5).
- Confidence: high for content (reports are committed); start/end times are from the transcript.
