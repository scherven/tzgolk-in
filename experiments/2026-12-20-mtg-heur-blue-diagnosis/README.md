---
id: 2026-12-20-mtg-heur-blue-diagnosis
title: Why blue loses for every bot on FDN — colour win rates, cast rates and win-when-cast from self-play
area: mtg
kind: analysis
status: done
started: 2026-12-20 09:32
ended: 2026-12-20 22:01
machine: mac
asked_by: user
recorded: reconstructed (transcript 4a81ad7f, scratchpad castrate.py; see Sources)
related: [2026-12-19-mtg-heur-selfplay-values, 2026-12-20-mtg-phase-ai-blue-trace]
---

## Question
The user asked: "show me the fdn color winrate vs the heuristic", and then "so we basically need to focus on the player in order to improve everything else". The colour gap is 15 points for bots and 1.4 for humans. Is it an engine problem (blue cards unsupported or misresolving), a casting problem (cards stuck in hand), or play skill? Every clean card-value target comes from self-play, so a colour bias in the player biases all of them. The user said "Sure" to the proposed diagnosis.

## Setup
- Data, no new games: the heur-lab FDN self-play records `mtg/data.nosync/heur-lab/sp/sp-{heur,net,phase,phasedecks}.jsonl`. These are 8,000 heuristic rooms (95,943 games), the play net (71,924), and phase fair (about 18k).
- Code, all uncommitted:
  - `code/colour_winrate.sh`: deck win rate by colour (≥3 cards) and by colour pair, plus single-colour card GIH vs 17Lands;
  - `code/colour_by_player.sh`: per-player colour spread and ρ vs 17Lands;
  - `code/castrate.py` + `code/cast_rates.sh`: per card drawn, cast, win when cast, win when stuck;
  - `code/blue_cards.sh`: per blue card, self-play vs 17Lands and cast rate.
- Also checked: phase parse coverage of FDN's 46 mono-blue cards, which had no Unimplemented abilities. The heuristic's play code (`mtg/room/src/heuristic.rs`) was read too.
- Phase-AI arm: phase's self-play is one of the players compared.

## Decision rule
None. This was a diagnostic to choose between "engine fix", "heuristic fix" and "trace phase games".

## Results
Heuristic self-play: deck win rate by colour, with share of decks.

| Colour | Win | Share |
|---|---|---|
| Green | 0.565 ±0.003 | 45% |
| White | 0.519 ±0.003 | 44% |
| Black | 0.507 ±0.004 | 35% |
| Red | 0.468 ±0.004 | 36% |
| Blue | **0.429** ±0.003 | 40% |

- Colour pairs range from WG 0.614 to UR 0.349.
- Single-colour card mean GIH, heuristic vs 17Lands: blue 0.424 vs 0.543, green 0.577 vs 0.541. Humans' five colours sit within 54.1–55.5%.

Per player:

| Player | ρ vs 17Lands (GIH-WR form) | Colour spread |
|---|---|---|
| heuristic | 0.17 | 15 pts |
| bridge play net | 0.38 | 17 pts |
| phase (heuristic drafts) | 0.40 | 12 pts |
| phase (phase drafts) | 0.31 | 12 pts |

Diagnosis:
- No unsupported blue abilities.
- Blue is cast as often as other colours: about 85% of draws for heuristic and phase, 76% for the net.
- Blue loses even when cast: 0.44 (heuristic) and 0.47 (phase), against 0.54–0.62 for W and G.
- Blue decks win 34% (heuristic) and 42% (phase) of short games, against 46% of long games.
- Almost every blue card is 5–17 points under its 17Lands rate. The counterspells are among the least cast: Refute 61%, Essence Scatter 69%.
- Heuristic play flaws:
  - attacks ignore flying (fliers are about 4 points worse for the heuristic and the net, 1 point for phase);
  - it casts everything at the first chance;
  - it treats every target as hostile.

## Verdict
- No engine bug. It's a play-skill problem shared by every bot: no patient, reactive blue game.
- Heuristic-specific flaws explain part of the heuristic's gap, but not phase's 7 points.
- The player sets the ceiling for every self-play-derived target.

## Next
- The user chose "Trace blue cards in phase" → 2026-12-20-mtg-phase-ai-blue-trace.
- The flying-attack fix to `heuristic.rs` was proposed but not done in this session.

## Sources
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`:
  - user and assistant messages 2026-12-20 14:32–15:06 UTC and 2026-12-21 02:59–03:01 UTC;
  - the Bash calls at those times are copied into `code/`.
- `castrate.py` is from `experiments/recovered/scratch/619014157578/scratchpad/`.
- Its outputs (`cast-*.json`) are in the live scratchpad only.
- Numbers are as printed in the session. High confidence.
