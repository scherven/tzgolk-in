## 5. Which sets and cubes run today

**172 of the 179 sets in phase's draft pools load.** The other 7 fail because the ban list empties one of their pack sheets
(2X2, BBD, CLB, CMM, CMR, CNS, UNF). A card is banned when phase can't read one of its rules clauses.

| Share of an average pack that phase supports | Sets | | Years | Sets | Average share |
|---|---|---|---|---|---|
| 0.99 or more | 5 | | 1993-2002 | 43 | 0.891 |
| 0.97 or more | 28 | | 2003-2013 | 45 | 0.950 |
| 0.95 or more | 67 | | 2014-2019 | 36 | 0.958 |
| 0.90 or more | 133 | | 2020 and later | 55 | 0.941 |

| Set | Cards banned | Share | | Set | Cards banned | Share |
|---|---|---|---|---|---|---|
| FDN | 0 | 1.000 | | BLB | 15 | 0.950 |
| DSK | 4 | 0.992 | | WOE | 25 | 0.948 |
| M10 | 11 | 0.991 | | ISD | 23 | 0.938 |
| M11 | 12 | 0.986 | | KTK | 22 | 0.931 |
| RTR | 21 | 0.965 | | MKM | 39 | 0.918 |
| ROE | 13 | 0.961 | | KHM | 43 | 0.900 |

`mtg/SET_COVERAGE.md` is out of date (it still lists 9 missing FDN cards).

### Games on DSK and KTK, against FDN

7,200 recorded room games per row (600 rooms), already on disk, so no new run was needed. Test E: **DSK and KTK pass with our players.**

| Players | Set | Unfinished games | Refused actions per 100 games | Games with one | ms per game | Slowest 1% | Choices per game |
|---|---|---|---|---|---|---|---|
| heuristic | FDN | 4 (too many objects) | 50.9 ±8.7 | 2.7% ±0.4 | 237 ±3 | 743 | 68.0 ±0.6 |
| heuristic | DSK | 0 | 43.7 ±4.5 | **10.0% ±0.7** | 238 ±3 | 566 | 81.5 ±1.0 |
| heuristic | KTK | 0 | 3.2 ±3.1 | 0.1% | 241 ±3 | 697 | 93.2 ±1.4 |
| phase:hard | FDN | 19 (too many objects) | 0 | 0 | 2,150 ±58 | 10,259 | 98.6 |
| phase:hard | DSK | 0 | 0 | 0 | 2,480 ±86 | 14,793 | 105 |
| phase:hard | KTK | **516 stuck (7.2%)** | 0 | 0 | 2,750 ±64 | 12,482 | 97.5 |

- Refused actions are retried with another choice, so they cost no games. On DSK they come from few cards: Fear of Exposure, Fear of Isolation, Rooms.
- phase's own AI stops at Taigam's Scheming (surveil 5) on KTK. Section 1 has the cause and the cure. Until then it is no fair opponent there.

### Other sets, 50 heuristic rooms each

@READY@

**Cubes.** The Pauper Cube loads: 440 of its 450 cards can be drafted. For a powered cube, 36 of 40 well-known cards are supported,
with all of the power nine. Missing: Oath of Druids, Channel, Emrakul the Aeons Torn, Time Vault. There is no powered cube list on
disk yet, so no powered room was run. What a cube still needs is in section 4: dual lands' colours, more than two colours, two-part names.

