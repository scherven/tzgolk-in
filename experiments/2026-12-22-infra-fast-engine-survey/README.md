---
id: 2026-12-22-infra-fast-engine-survey
title: Faster Magic engines others have written
area: infra
kind: analysis
status: done
started: 2026-12-22
ended: 2026-12-22
machine: mac
asked_by: user
recorded: live
related: [2026-12-22-infra-compact-fdn-engine, 2026-12-22-infra-gpu-engine-merit]
---

## Question
User, 2026-12-22: "Look for any other faster engines we could use, or into managym or things like that that could help. Why does each one need new code?"

## Setup
Web and GitHub search, then the projects' own readmes, design notes and benchmark pages, read online on 2026-12-22. Nothing was downloaded, built or run. `code/names.py` looks for our three
sets' cards in Antikythera's file list and known issues. Our own speed: 200 games of the random player on the Mac, 4 threads, human FDN decks.

## Decision rule
None set before. A candidate must have FDN complete, copy a game cheaply, and be free to use.

## Results
**Speeds are the projects' own claims, on different computers, decks and random players: read them as orders of magnitude.**

| Engine | Language, licence | Random games per core-second | FDN | DSK | KHM | Remarks |
|---|---|---|---|---|---|---|
| phase (ours, measured) | Rust, Apache-2.0 | 11 | 262 of 271 | 241 of 271 | 232 of 275 | 200 games took 18.3 s of processor time; cards without a missing clause on 2026-12-16, before our later card fixes |
| [dirac](https://github.com/adams-shaun/gorge), in gorge | Go, Apache-2.0 | 1,180 | 517 of 517 | 254 of 276 | not listed | copies a game in 0.3 µs; checked against gorge at every decision, so it shares gorge's mistakes. Card tables are built from Forge's GPL scripts. Given up for gaussian |
| [Antikythera](https://github.com/Epistemic-Technology/Antikythera) | Rust, MIT | 945 to 1,195 on random two-colour decks (November); 3,800 on simple ones | 517 of 517 | 276 of 276 | 277 of 305 | copy about 3 µs; 26,779 rules tests; lists 182 known faults in particular interactions. One author, two months old |
| [managym](https://github.com/manabot-community/manabot) | Rust, MIT | about 140 (6.9 to 7.7 ms a game, two fixed decks) | 517 | no | no | the only one with a trained net on it. Their FDN training ran at 14,885 games an hour, about 4 a second |
| gorge | Go, Apache-2.0 | 55 to 61 | all | most | ? | given up |
| [SA-engine](https://github.com/smallchao/SA-engine) | Rust, Apache-2.0 | 33 | 99% of formats claimed | | | |
| [gaussian](https://github.com/mtg-by-numbers/gaussian) | Rust, Apache-2.0 | about 1,400 (698 µs, two seats, marked stale) | 258 of 286 | 194 of 286 | 195 of 280 | in the making, Commander first; its card counts are our lists against its own list of compiled cards |
| [mtg-kernel](https://github.com/mtg-kernel/mtg-kernel) | Rust, MIT | 76 a thread (draft-zero's patched version) | 43 of 286 in October | no | no | |
| XMage, Forge | Java | 2 and 1 (gorge's measurement) | all | all | all | |
| [mtg-gpu-engine-training](https://github.com/ksiondag/mtg-gpu-engine-training) | CUDA, MIT | no figure | no (only FRA) | no | no | its author calls it an unfinished experiment |

- Antikythera has files for 285 of the 286 cards in our FDN pool (not Temporal Manipulation), 284 of 286 for DSK, 255 of 280 for KHM. Eight of our FDN cards are named in its list of faults
  (Doubling Season, Omniscience, Thousand-Year Storm, Witness Protection, Liliana, Muldrotha, Run Away Together, Abyssal Harvester).
- [draft-zero](https://github.com/danieljbrooks/draft-zero) trained on gorge with all FDN decks: 192,350 games without an engine error. Its conclusion: the engine was no longer the limit, what the
  net learned from was.

**Why a new set needs new code.** A card is a short description made of building blocks; each block is code. Burst Lightning is two known ones (damage, kicker). Abhorrent Oculus says "manifest
dread": a card played face down, turned up later, is a new thing for the engine, once, and then 27 DSK cards can use it. Foretell does the same for 37 KHM cards. phase and Antikythera have already
paid this for most sets; our own compact engine would start at zero.

**gaussian, looked at again (2026-12-22, read online, not downloaded):** its roadmap has the whole Foundations set as current work, target December 26. Today 36% of 20,000 human FDN decks are fully covered, so about
13% of pairings; among the 28 missing are Chandra, Liliana, Niv-Mizzet, Doubling Season. It refuses cards it can't read rather than guess. Lockstep with a second engine: 191 of 1,000 Commander games identical. A search step by undoing
costs 15,486 instructions, a copy 50,869. One author. No faster than Antikythera by its own figures.

## Verdict
Antikythera is worth a real test: all of FDN and DSK, most of KHM, MIT, Rust like ours, and by its own figures 50 to 100 times phase. dirac is the faster of the two on paper but abandoned.
managym is worth reading for its training, not as an engine for us: slower than those two and without DSK and KHM.

What a change would cost: our player, floor and encoder read phase's objects directly, so they would need porting, and nets trained on one engine may not carry over to the other. The test
should therefore come before the long run is judged a success, not after several of them.

## Next
With the user's yes: download Antikythera (about 38 MB), read its build scripts, then (1) time it on our human FDN decks with the random player, same computer as phase, (2) rebuild our
puzzles and FDN_AUDIT findings in it and compare rulings, (3) list what the floor and encoder need that it doesn't offer. Stop if it is less than 10 times as fast on real decks.

## Sources

