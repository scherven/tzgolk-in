---
id: 2026-12-22-mtg-floor-review-probes
title: mtg floor review (which floor rules are wrong, and a paired reading of the ablation)
area: mtg
kind: probe
status: done
started: 2026-12-22 10:02
ended: 2026-12-22 10:36
machine: mac
asked_by: user
recorded: live
related: [2026-12-22-mtg-rules-floor, 2026-12-22-mtg-floor-ablation]
---

## Question

The user: "look over the new heuristic and see if you can spot any issues, any
tests that we haven't run, any improvement ideas you have, or any concerns. Do
you think it can actually serve a better basis for a net?" The floor's own
zeros (0 harmful, 0 does-nothing) are true by construction; nobody had measured
how often it strikes or forces the wrong thing.

## Setup

- Code: floor.rs at 5ccf0fb, `cargo build --release --bin mtg`, phase 14c2535128.
- `code/probes.py` -> probes.json: 17 positions built to trip a suspected rule,
  `mtg puzzles --agents floor --runs 20`; `code/lifelink.json` (6 runs);
  `code/read.py` reads which options have weight 0 (struck) or are forced.
- `code/strikes.py`: strikes per card in traced games: floor vs heuristic, 240
  games on HEAD (seed 7100, 5 threads; the 200 human decks taken from
  floor-ablate's event file), and the 1,000 mirrored floor-final games.
- `code/paired.py`: floor-ablate variants compared game by game with `full`
  (same seeds, same decks in every variant).
- The three benchmark puzzle files, floor, 3 runs.
- phase's AI is not an arm in games here: the Mac was loaded and phase's search
  is time-limited. It is the opponent in one lifelink probe.

## Decision rule

None set in advance. The probes are positions where the right option is clear.

## Results

Probes on HEAD (`results/probes-head.txt`), times struck / times offered:
- Burnished Hart's ability 160/160; Reassembling Skeleton's 100/100;
  Chronomaton (+1/+1 counter on itself) 40/40; Night's Whisper 40/40; Fog 80/80
  (dies 20/20 with Fog in hand); Vampire Gourmand's "sacrifice to draw" 20/20.
- Sign in Blood: targeting itself struck 20/20 and cancel struck, so only the
  opponent is left as a target.
- Vivien Reid +1 16/28, Squad Rallier 8/27: depends on the one sampled library.
- Gain-land struck 20/20 though the two-drop is castable after either land; the
  control with a basic is open 20/20.
- Lifelink: forced "lethal" into a 1/1 lifelink blocker with the opponent at 3.
  It lives on 1 and kills the floor on the swing back: lost 6/6 vs heuristic and
  6/6 vs phase:hard; the control without lifelink wins 6/6.

240 games on HEAD vs heuristic (66.7%, s.e. 3.0; `results/strikes-head-HH.json`):
Burnished Hart 63/63, Squad Rallier 22/61, Vampire Gourmand 11/11, gain-lands
struck in 54 of 83 offers. In the older floor-final HH games 97 decisions struck
a gain-land; by a mana count 24 of them had the same casts with either land.
Of 9,992 judged decisions 1,395 were idle-step passes and 1,064 forced lands.

Benchmark on HEAD: floor 20/16/15, unchanged from floor-final.

Paired ablation (`results/ablation-paired.txt`; off-unused and off-opening not
in yet), against `full` (50.45): net-vs-net -0.80 +- 0.94; off-cancel
+2.30 +- 0.55; off-idle -1.18 +- 0.46; off-nothing -1.00 +- 0.38; off-combat
-0.70 +- 0.23; off-land +0.03 +- 0.65.

The probes were not run on the 08:01 program (a wrong run: it exited with its
usage text, having no `puzzles` command).

### After the fixes (the user: "Fix them")

floor.rs and combat.rs in this record's second commit. Cards and lands gained
count in what a play is worth; a trade paid for with board or life is never
struck for its price alone and never forced; a look through a library is not
"nothing" but no gain either; prevention and what an ability does for its own
source count; lifelink and creatures that can't attack count in lethal, blocks
and swing-back; harmful needs a finished look-ahead; mulligans count the cards
put back; a land's enters trigger resolves before spells are counted.
`Declaration::facts` is unchanged, since nets are trained on it.

- New regression puzzles mtg/puzzles/floor.json: 14/14 (old code 3/14,
  `results/puzzles-before.txt`; F14 passed there too and guards a fault made
  and fixed on the way, a forced Campus Guide search). Controls still struck
  (`results/controls-fixed.txt`). Benchmark unchanged 20/16/15, open 6/6. Unit
  tests 7/7.
- Traced, same 240 games vs heuristic (`results/strikes-fixed-HH.json`):
  Burnished Hart and Squad Rallier never struck; Vampire Gourmand open 11/11.
- net i00080 + floor vs the plain net, same 1,200 games (`code/compare.sh`,
  `results/net-old-vs-fixed.txt`): old 52.25, fixed 52.42, +0.17 +- 0.26 paired;
  10 results differ. No measurable gain in strength for this net.
- Plain net vs plain net, 60 games: identical decision for decision.

## Verdict

- The floor strikes good plays, by rule and every time, for whole classes of
  card: card advantage paid for with board or life, effects on the ability's own
  source, damage prevention. Forced lethal is not always lethal (lifelink).
- The cancel rule costs this net about 2 points and the idle rule gains about 1.
  Unpaired (s.e. 1.6 per difference, 3-point rule) both would read "no effect".
- The wrong strikes cost this net next to nothing (+0.17 +- 0.26 once fixed): it
  seldom wanted those plays. They matter for what a net can learn under the floor.
- By code reading at first, since fixed (the budget one has no test): `Harmful` ignores that the budget ran out; creatures
  that can't attack count in the swing-back; "keep any 5" never fires because the
  engine shows 7 cards at every mulligan decision.

## Next

- Read floor-ablate paired (`code/paired.py`) when its last two variants finish.
- Not changed: the cancel rule, hard strikes vs hints, look-ahead spent on idle
  steps and forced lands.
- Rollout audit of each struck or forced option, per rule.
- Then two training arms from i00080, equal wall time, with and without floor.

## Sources

- Run folders floor-final, floor-ablate (mirrored to the Mac, 10:05).
- `reports/Rules floor 2026-12-22.md`; `mtg/ai/src/floor.rs`, `combat.rs`,
  `mtg/room/src/timing.rs`, `obs.rs`; engine `game/mulligan.rs`.
