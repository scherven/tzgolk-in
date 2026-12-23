# Check of the engine patches (tzgolk/layer 84ec2a51)

By an agent that hadn't written them, 2026-12-22 evening. Nothing in the engine was changed. Judged: `git archive` of 84ec2a51 in a folder `eng`, with two functions added for the tests only (`instr.py`: all fields in words, the question listed anew); this crate stands beside it. `ws/both.rs.diff` and `wsbuild.sh`, `which.sh`: a private copy of `mtg/aky`'s comparison with phase that also names the sources tapped.

    crit walk fdn|rnd GAMES SEED THREADS DEALEVERY [LOOKFROM LOOKTO]   shown state, serials, deals; ROUGH=1 adds combat, AFTER=1 compares the answers' effect
    crit boards N SEED THREADS BIG          declarations against the full lists; LOOK=1 prints the play
    crit pay N SEED THREADS all|fdn         payments against every way to pay
    crit det fdn|rnd N SEED THREADS         the same game from its history, from a clone on another thread, with and without looking
    crit leak SEEDS, crit start SEEDS       what ids, serials and option order tell; who starts

Profile `dbg` has debug assertions and overflow checks. Counts per run: `counts/`.

## Faults

1. **Too many Treasures sacrificed.** As soon as one is needed all of them count as ordinary sources before permanents that make several mana: {1}{R}{R} with three Treasures and a Bloom Tender burns three where two do. 1,061 of 560,164 casts with FDN's sources (Elvish Archdruid, Bloom Tender). `crit pay 1 500403 1 fdn`
2. **A dealt world remembers the true cards.** `state.lki` and `state.serial(old id)` of a card that went to a hidden place this turn (drawn, put back in a mulligan, returned to hand) still give the true card. `crit walk fdn 60 0 3 10`
3. **Cards put on the bottom in a random order count as known, each in its place**, for both players, and deals keep that order (Spinner of Souls, FDN). `ROUGH=1 crit walk fdn 1 6496 1 40`
4. **A card returned to a hand in public isn't known to the opponent** and is dealt away (Gleaming Barrier, seed 3 step 429 of the run in 2).
5. **A cast is offered that can't be made** (from upstream): Run Away Together with creatures of one player only. After the first target the cast is undone without a word and not offered again until something changes. 54 in 1,500 games. `crit walk fdn 1 165 1 10`
6. **The list of a trampler's damage misses divisions** when the planeswalker it attacked is gone (upstream): the last blocker is taken for the player. The direct call is right. `crit boards 1 406361 1 5`
7. Two questions in the middle of an action asked without a snapshot, whole pool only; the counter sees them, a debug build panics: Aveline de Grandpré turned face up beside another (`crit walk rnd 1 1151 1 10`), Soul Immolation after X (`TELL=1 crit det rnd 1 248 1`).
8. Rare, whole pool only: a block that disobeys "must be blocked" accepted when there are more than 1,024 declarations (`crit boards 1 200022 1 16`, 7 of 307,380); two of twelve forced attackers accepted beside a tax (`crit boards 1 202639 1 16`); `can_block_pair` false for a block the lists hold (`crit boards 1 204031 1 16`); lands that ask life or have one ability with a choice (Mana Confluence, Restless Anchorage) are tapped after creatures and after a Treasure (`crit pay 300000 0 3 all`).

Not in the notes: the lists offer attacks whose tax can't be paid (the direct call says `CantPay`; by the list the attackers stay at home); `serial(id)` is None for the copy of a spell that has resolved; object ids tell the card (40 of 40 ids of the opponent's cards always were the same card, 20,000 seeds of one deck); the options of a library search stand in the library's order.

## What held

Shown state, serials, deals: see the counts. Serials tell nothing (worst 2.8 standard deviations over 20,000 seeds); deals spread each hidden card evenly (7,236 places, 1,500 deals each). Same games in the debug build (one hash for 600 FDN games). Payment against phase, both engines playing the same games: 355 payments differ in 69,175 views; 198 are Soulstone Sanctuary's own ability (named in the notes), 111 differ only in which of two lands of one name, 24 have another number tapped, 22 are other basic lands. Of the last three groups the cause wasn't looked for one by one.
