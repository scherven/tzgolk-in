# Moving the player to Antikythera: design

Started 2026-12-22. Record, conditions and results: `experiments/2026-12-22-mtg-engine-switch`. Reading notes with file and line: `mtg/data.nosync/engines/notes/*.md` (not in git).

## What stays the same, and what doesn't

**Same meaning, same place.** For the same position, every input byte, sparse id and hidden input is what `mtg/ai/src/play.rs` writes on phase. For the same option, the action id and the option's features are the same. `spec()` is the same apart from
`rules_version`, so nets load in both programs. A net trained here can be tested in phase, against phase's AI, the old net and the puzzles.

**The list of options is Antikythera's: legal and complete.** phase's shortcuts are not copied. Deliberate differences, all of them (add to this list, never leave one out):

| | phase | here | why |
|---|---|---|---|
| Backing out of a cast (`CancelCast`) | offered at most steps | never | only castable spells are offered; it only invites loops |
| Who starts | asked, always answered "me" by the floor | decided by the deal | no real choice |
| Scry, surveil | keep none, all or one | every subset (still encoded as "cards kept on top") | phase leaves out legal choices |
| Several cards to pick (discard 2, bottom, order) | sets, capped | one at a time | complete, and options stay few |
| Targets, kicker, extra costs, X | targets first | the engine's order | same choices |
| Splitting trample damage | phase's one split and ours | the same short list | up to 512 splits otherwise |
| Priority after an empty attack, and in turn 1's draw step | not asked | passed silently | nothing is lost, same rhythm |
| Mulligans | first player finishes, then the second | the engine's order | neither sees more |
| Combat | whole declarations or one creature at a time | one creature at a time only | the only way still trained |
| Limits per game | 5 s engine, 5 s floor, on the clock | counts of steps | the same game on every computer, exact replay |
| Mana payment | automatic | automatic, sources sorted by phase's rule | games stay comparable |

## Parts

- `mtg/antikythera.nosync`: the engine, our branch `tzgolk/base` on GitHub's 55367f25. Small patches of ours: the board as it stands at a question asked while an effect resolves; a serial number per card that follows it through
  zones (dealt after a shuffle, so that it gives nothing away); public legality checks and direct declaration of attacks, blocks and damage; new hidden cards at such a question without losing it; phase's order of tapping lands; the deal decides who starts.
- `mtg/aky`: our layer, program `aky-play`.
  - `View`: plain data, everything a seat may know and its options, independent of the engine. Encoder, heuristic, combat steps and the floor's simple rules read only this.
  - `View` from Antikythera (the game) and `View` from phase (tests only).
  - Game, floor with look-ahead, loss check, puzzles, agents (`random`, `heuristic`, `floor`, `floor_random`), command line as `mtg-play`.

## How it is proved right

1. **Encoder:** on hundreds of thousands of positions from real phase games, encoding `View`-from-phase gives exactly phase's own bytes. This tests the encoder alone.
2. **Reading the engine:** the same position set up in both engines gives the same `View`, field by field. This tests the reading alone.
3. **Floor:** puzzles, and the same positions judged by both floors: bans, forced plays and hints.
4. **Games:** the same agents in both programs: win rates, length, mulligans, attacks, blocks, decisions by kind.
5. **Nets:** the old net plays in both programs and is as strong against the floor in each.
6. **Soundness:** nothing hidden leaks (changing the hidden cards changes no input), exact replay, same games on Mac and PC, 100,000 games without a crash, debug build for unforeseen questions.

Each part is checked by someone who didn't write it.
