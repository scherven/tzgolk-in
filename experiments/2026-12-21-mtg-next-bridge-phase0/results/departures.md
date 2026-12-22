# Search departures from the net

Searched decisions with more than one legal move: 8426; confident (search's best ≥ 0.9): 5489; the search departs from the net's top move on 845 (15.4%).

"Mass moved" is the search's probability on its move minus its probability on the net's move, summed: how much policy the departures in a row would shift.

## By decision kind

| | decisions | departs | rate | mass moved |
|---|---|---|---|---|
| priority | 5489 | 845 | 15.4% | 825.5 |

## By phase (whose turn)

| | decisions | departs | rate | mass moved |
|---|---|---|---|---|
| Main1 (mine) | 3106 | 631 | 20.3% | 617.1 |
| Main2 (mine) | 347 | 52 | 15.0% | 50.6 |
| Upkeep (mine) | 464 | 36 | 7.8% | 35.0 |
| Draw (mine) | 512 | 27 | 5.3% | 26.5 |
| Main1 (theirs) | 130 | 25 | 19.2% | 24.7 |
| Untap (theirs) | 81 | 15 | 18.5% | 14.5 |
| Untap (mine) | 73 | 15 | 20.5% | 14.3 |
| Upkeep (theirs) | 61 | 7 | 11.5% | 6.8 |
| End (mine) | 83 | 6 | 7.2% | 5.5 |
| Damage (mine) | 61 | 4 | 6.6% | 4.0 |
| BeginCombat (mine) | 115 | 4 | 3.5% | 3.8 |
| End (theirs) | 43 | 3 | 7.0% | 3.0 |
| Draw (theirs) | 65 | 3 | 4.6% | 3.0 |
| Attackers (mine) | 67 | 3 | 4.5% | 3.0 |
| Blockers (mine) | 41 | 3 | 7.3% | 2.8 |
| EndCombat (theirs) | 28 | 2 | 7.1% | 2.0 |

## By turn

| | decisions | departs | rate | mass moved |
|---|---|---|---|---|
| 12+ | 1831 | 243 | 13.3% | 237.4 |
|  7 | 436 | 68 | 15.6% | 66.4 |
|  8 | 368 | 64 | 17.4% | 62.5 |
|  6 | 385 | 64 | 16.6% | 62.3 |
|  9 | 421 | 62 | 14.7% | 60.2 |
| 10 | 384 | 58 | 15.1% | 56.8 |
|  5 | 316 | 58 | 18.4% | 56.6 |
| 11 | 375 | 54 | 14.4% | 53.2 |
|  3 | 255 | 54 | 21.2% | 53.1 |
|  4 | 296 | 53 | 17.9% | 51.7 |
|  1 | 171 | 29 | 17.0% | 28.5 |
|  2 | 122 | 20 | 16.4% | 19.5 |
|  0 | 129 | 18 | 14.0% | 17.2 |

## Net's move class → search's move class (departures only; the rate column is meaningless here)

| | decisions | departs | rate | mass moved |
|---|---|---|---|---|
| cast → cast | 153 | 153 | 100.0% | 149.9 |
| cast → pass | 104 | 104 | 100.0% | 101.5 |
| pass → cast | 70 | 70 | 100.0% | 68.3 |
| other → other | 64 | 64 | 100.0% | 62.2 |
| land → pass | 57 | 57 | 100.0% | 56.1 |
| land → land | 51 | 51 | 100.0% | 49.7 |
| land → other | 51 | 51 | 100.0% | 49.0 |
| pass → land | 37 | 37 | 100.0% | 36.2 |
| land → cast | 35 | 35 | 100.0% | 34.3 |
| pass → activate | 31 | 31 | 100.0% | 30.3 |
| select → select | 29 | 29 | 100.0% | 28.5 |
| cast → land | 25 | 25 | 100.0% | 24.5 |
| other → select | 23 | 23 | 100.0% | 22.6 |
| select → other | 18 | 18 | 100.0% | 17.7 |
| other → pass | 16 | 16 | 100.0% | 15.8 |
| activate → pass | 15 | 15 | 100.0% | 14.8 |
| other → land | 14 | 14 | 100.0% | 13.6 |
| cast → activate | 14 | 14 | 100.0% | 13.4 |
| pass → other | 11 | 11 | 100.0% | 10.8 |
| cast → other | 11 | 11 | 100.0% | 10.7 |

## Cards the net plays where search does something else

| | departures | mass moved |
|---|---|---|
| land Plains → land | 16 | 15.6 |
| land Swamp → pass | 15 | 14.9 |
| land Plains → other | 15 | 14.6 |
| land Plains → cast | 13 | 12.7 |
| land Plains → pass | 13 | 12.7 |
| land Forest → land | 11 | 10.7 |
| land Swamp → other | 11 | 10.6 |
| land Forest → other | 11 | 10.6 |
| land Mountain → pass | 10 | 9.9 |
| land Swamp → cast | 10 | 9.9 |
| land Forest → pass | 8 | 7.9 |
| land Swamp → land | 8 | 7.7 |
| land Island → pass | 8 | 7.7 |
| land Mountain → other | 8 | 7.5 |
| land Mountain → land | 7 | 6.8 |
| land Island → land | 6 | 5.9 |
| cast Goblin Boarders → cast | 6 | 5.9 |
| land Island → other | 6 | 5.8 |
| land Island → cast | 5 | 4.9 |
| cast Banishing Light → cast | 5 | 4.8 |
| cast Gutless Plunderer → cast | 4 | 4.0 |
| cast Prideful Parent → cast | 4 | 4.0 |
| cast Treetop Snarespinner → cast | 4 | 4.0 |
| cast Eaten Alive → pass | 4 | 4.0 |
| cast Soul-Shackled Zombie → cast | 4 | 3.9 |

## Cards search plays where the net does something else

| | departures | mass moved |
|---|---|---|
| land Plains (net: land) | 15 | 14.6 |
| land Plains (net: pass) | 12 | 11.7 |
| land Swamp (net: pass) | 12 | 11.6 |
| land Island (net: land) | 10 | 9.8 |
| land Swamp (net: land) | 9 | 8.8 |
| activate Squad Rallier (net: pass) | 8 | 7.9 |
| land Mountain (net: land) | 7 | 7.0 |
| cast Luminous Rebuke (net: pass) | 7 | 6.9 |
| land Swamp (net: cast) | 7 | 6.8 |
| cast Quick-Draw Katana (net: pass) | 6 | 5.9 |
| land Plains (net: cast) | 6 | 5.9 |
| land Forest (net: land) | 6 | 5.9 |
| activate Hungry Ghoul (net: pass) | 6 | 5.7 |
| land Island (net: cast) | 5 | 5.0 |
| land Mountain (net: pass) | 5 | 5.0 |
| cast Burst Lightning (net: pass) | 5 | 5.0 |
| activate Cathar Commando (net: pass) | 5 | 5.0 |
| land Island (net: other) | 5 | 5.0 |
| cast Erudite Wizard (net: cast) | 5 | 4.9 |
| cast Courageous Goblin (net: cast) | 5 | 4.9 |
| cast Bushwhack (net: cast) | 4 | 4.0 |
| cast Burglar Rat (net: cast) | 4 | 4.0 |
| cast Helpful Hunter (net: cast) | 4 | 4.0 |
| cast Ajani's Pridemate (net: cast) | 4 | 4.0 |
| cast Think Twice (net: pass) | 4 | 4.0 |

## Combat: attacks and blocks that differ

| | departures | mass moved |
|---|---|---|
