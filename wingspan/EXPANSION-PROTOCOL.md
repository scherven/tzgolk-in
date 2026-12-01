# Protocol for implementing an expansion

Each expansion (European, Oceania, Asia (birds and rules only, **no Flock or Duet
mode**), Americas, promo packs) is implemented as a separate step, in this order.
Read this whole file first.

## 0. Ground rules

- Correctness of the rules comes first. The engine trains an AI, so a wrong rule
  silently corrupts everything downstream.
- **The user is asleep.** When a rule is ambiguous:
  - pick the most rule-faithful reading, ranked printed card > card ruling >
    rulebook/appendix > general ruling;
  - implement that reading;
  - log it in `wingspan/DECISIONS-PENDING.md` (append; one entry per decision,
    giving the question, the options, what you chose and why, and the sources).
    Never decide silently.

  The user's earlier decisions (RULES-CORE.md §11, Q1–Q14) still apply. In
  particular:
  - **Q11 decline policy:** offer a decline wherever declining can affect other
    players; apply self-only benefits without asking.
  - **Q5:** predator results are automatic once the power runs.
  - **Q8/Q9:** hunted cards and bonus discards are public.
  - **Q13:** forced decisions are auto-applied.
- Every expansion must be a **game option**. `Config.sets` is a bitmask by
  `data::Set`. A core-only game must behave exactly as before: all existing
  tests stay green, and the fuzz results stay the same.
- Do not touch `rs/`. It is a different game, with a live training campaign.
- Do not commit `reference/`. Rulebooks and wingsearch JSON are licensed
  material and stay gitignored. Do not put card power or flavour text in
  committed files (DESIGN.md §5). Names, numbers and our own encodings are fine.
- Commit on the current branch (`wingspan-engine`) in coherent steps. Message
  lines end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Stage
  only `wingspan/` paths; the user has unrelated uncommitted changes under `rs/`.

## 1. Sources (`wingspan/reference/`, local only)

- Rulebooks as text, with the PDFs alongside:
  - `rulebooks/WS_EE_Rulebook_r4.txt`
  - `rulebooks/WS_OE_Rulebook_r9.txt`
  - `rulebooks/WS_Asia_Rulebook_r9.txt` and `rulebooks/WS_Asia_Appendix_r7.txt`
  - `rulebooks/WS_AE_Rulebook_r12.txt` and `rulebooks/WS_Amer_InsertPaper.txt`
  - `rulebooks/WS-Fan_Rules_*.txt` (promo packs)

  The `pdftotext -layout` output interleaves columns, so read carefully, and
  fall back to the PDF pages (Read tool with `pages`) when text is garbled.
- Card data: `wingsearch/master.json`.
  - `Set` is one of european, oceania, asia, americas, promoUS, promoCA,
    promoUK, promoNZ, promoEurope, promoAsia.
  - Each card has "Power text", "Color", "Predator", "Flocking", "Note",
    `rulings` (each with a source), and `additionalRulings` (ids in
    general.json).
  - Also in `wingsearch/`: `bonus.json`, `goals.json`, `general.json`
    (general rulings, some for specific expansions) and `hummingbirds.json`
    (Americas hummingbird cards).
- wingsearch is a community project. Rulebook and printed card beat it. Watch
  for rulings sourced from other products: one "core" ruling came from
  *Wingspan Pocket* and was rejected.

## 2. Steps for each expansion

1. **Rules document** `wingspan/RULES-<SET>.md`, in the style of RULES-CORE.md:
   numbered rules, each citing its source. Cover every rules change:
   - setup;
   - new components (dice, mats, nectar, …);
   - the new power colours and their timing (teal round-end, yellow game-end, …);
   - changes to round-end order;
   - new goals and bonus cards with exact scoring;
   - every new mechanic the cards introduce.

   Add a per-family list of the set's powers with their rulings. Mark choices
   [DECISION] and log them as in §0.
2. **Engine changes**, as new frames and data following DESIGN.md:
   - frames, steps with fixed ids, `Step::index`;
   - canonical orders, with completability checks (DESIGN §3.1);
   - chance as explicit chance frames;
   - hidden information tracked so that `determinize` stays correct. Extend
     `determinize.rs` and its tests for any new hidden zone.

   Update `tools/gen_cards.py` if new data fields are needed and regenerate.
   Extend `invariants.rs` for every new zone or resource.
3. **Power table:** add the set's birds to `src/data/powers.rs` (a
   `<set>_power(name)` function, wired into `power::power_of` for that set).
   Every bird must be encoded; a test asserts full coverage.
4. **Tests**, citing rules as `§<SET>-x.y` or the core `§x.y`:
   - `tests/powers_<set>.rs`: every bird of the set named in some family test
     that runs its power through a real turn;
   - rules tests for each mechanic;
   - fuzz with the set enabled (`fuzz --sets <list>`), plus a test in
     `tests/fuzz.rs`.

   Run `cargo test` and `cargo run --release --bin fuzz -- --games 3000` (with
   and without the set) before every commit.
5. **Status:** make `tools/status.py` show the set's bars (encoded / tested /
   reviewed out of the set's bird count). Tick `tools/milestones.txt`.
   Regenerate `STATUS.md`.
6. Report back:
   - what changed in the engine;
   - the decisions logged;
   - anything left unimplemented, which must be listed in STATUS/milestones as
     not done, never hidden;
   - test and fuzz results.

   The coordinator then runs independent reviews and sends fixes back.
