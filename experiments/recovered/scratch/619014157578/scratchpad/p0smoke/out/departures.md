# Search departures from the net

Searched decisions with more than one legal move: 734; confident (search's best ≥ 0.9): 494; the search departs from the net's top move on 74 (15.0%).

"Mass moved" is the search's probability on its move minus its probability on the net's move, summed: how much policy the departures in a row would shift.

## By decision kind

| | decisions | departs | rate | mass moved |
|---|---|---|---|---|
| priority | 494 | 74 | 15.0% | 72.2 |

## By phase (whose turn)

| | decisions | departs | rate | mass moved |
|---|---|---|---|---|
| Main1 (mine) | 261 | 49 | 18.8% | 47.6 |
| Main2 (mine) | 32 | 8 | 25.0% | 7.9 |
| Upkeep (mine) | 43 | 6 | 14.0% | 6.0 |
| Draw (mine) | 53 | 5 | 9.4% | 4.9 |
| Untap (mine) | 11 | 2 | 18.2% | 1.9 |
| Main1 (theirs) | 14 | 1 | 7.1% | 1.0 |
| Untap (theirs) | 4 | 1 | 25.0% | 1.0 |
| BeginCombat (mine) | 9 | 1 | 11.1% | 1.0 |
| Attackers (mine) | 8 | 1 | 12.5% | 1.0 |
| EndCombat (mine) | 10 | 0 | 0.0% | 0.0 |
| Blockers (mine) | 5 | 0 | 0.0% | 0.0 |
| End (mine) | 8 | 0 | 0.0% | 0.0 |
| Damage (mine) | 6 | 0 | 0.0% | 0.0 |
| Draw (theirs) | 3 | 0 | 0.0% | 0.0 |
| Main2 (theirs) | 3 | 0 | 0.0% | 0.0 |
| End (theirs) | 9 | 0 | 0.0% | 0.0 |

## By turn

| | decisions | departs | rate | mass moved |
|---|---|---|---|---|
| 12+ | 163 | 19 | 11.7% | 18.7 |
|  7 | 37 | 10 | 27.0% | 9.7 |
|  3 | 18 | 6 | 33.3% | 5.9 |
|  8 | 40 | 6 | 15.0% | 5.8 |
|  5 | 20 | 6 | 30.0% | 5.8 |
| 10 | 34 | 5 | 14.7% | 4.9 |
|  6 | 37 | 5 | 13.5% | 4.9 |
|  9 | 45 | 5 | 11.1% | 4.7 |
|  4 | 31 | 4 | 12.9% | 3.9 |
| 11 | 29 | 3 | 10.3% | 3.0 |
|  0 | 13 | 3 | 23.1% | 2.9 |
|  2 | 11 | 1 | 9.1% | 1.0 |
|  1 | 16 | 1 | 6.2% | 1.0 |

## Net's move class → search's move class (departures only; the rate column is meaningless here)

| | decisions | departs | rate | mass moved |
|---|---|---|---|---|
| cast → cast | 12 | 12 | 100.0% | 11.7 |
| pass → cast | 11 | 11 | 100.0% | 10.8 |
| other → other | 9 | 9 | 100.0% | 8.7 |
| cast → pass | 7 | 7 | 100.0% | 6.9 |
| land → land | 6 | 6 | 100.0% | 5.7 |
| land → other | 5 | 5 | 100.0% | 4.9 |
| pass → land | 5 | 5 | 100.0% | 4.9 |
| land → pass | 5 | 5 | 100.0% | 4.9 |
| other → pass | 3 | 3 | 100.0% | 3.0 |
| pass → activate | 3 | 3 | 100.0% | 2.9 |
| select → select | 2 | 2 | 100.0% | 2.0 |
| cast → land | 2 | 2 | 100.0% | 1.8 |
| other → land | 1 | 1 | 100.0% | 1.0 |
| select → other | 1 | 1 | 100.0% | 1.0 |
| cast → activate | 1 | 1 | 100.0% | 1.0 |
| land → cast | 1 | 1 | 100.0% | 1.0 |

## Cards the net plays where search does something else

| | departures | mass moved |
|---|---|---|
| land Plains → land | 3 | 2.9 |
| land Plains → other | 2 | 2.0 |
| land Swamp → pass | 2 | 2.0 |
| land Mountain → other | 2 | 2.0 |
| land Island → pass | 2 | 1.9 |
| land Forest → other | 1 | 1.0 |
| cast Gutless Plunderer → cast | 1 | 1.0 |
| cast Crystal Barricade → pass | 1 | 1.0 |
| cast Thrill of Possibility → pass | 1 | 1.0 |
| cast Gutless Plunderer → pass | 1 | 1.0 |
| cast Bushwhack → activate | 1 | 1.0 |
| cast Courageous Goblin → pass | 1 | 1.0 |
| cast Squad Rallier → cast | 1 | 1.0 |
| cast Exemplar of Light → cast | 1 | 1.0 |
| cast Skyship Buccaneer → cast | 1 | 1.0 |
| cast Ashroot Animist → cast | 1 | 1.0 |
| cast Marauding Blight-Priest → pass | 1 | 1.0 |
| land Bloodfell Caves → land | 1 | 1.0 |
| cast Eaten Alive → cast | 1 | 1.0 |
| cast Angel of Finality → cast | 1 | 1.0 |
| cast Serra Angel → cast | 1 | 1.0 |
| cast Fleeting Flight → pass | 1 | 1.0 |
| land Mountain → cast | 1 | 1.0 |
| land Forest → pass | 1 | 1.0 |
| cast Thrill of Possibility → cast | 1 | 1.0 |

## Cards search plays where the net does something else

| | departures | mass moved |
|---|---|---|
| cast Luminous Rebuke (net: pass) | 3 | 2.9 |
| land Plains (net: pass) | 2 | 2.0 |
| land Mountain (net: land) | 2 | 2.0 |
| cast Faebloom Trick (net: pass) | 2 | 2.0 |
| activate Squad Rallier (net: pass) | 2 | 1.9 |
| land Swamp (net: pass) | 2 | 1.9 |
| land Island (net: land) | 2 | 1.8 |
| cast Vampire Gourmand (net: cast) | 1 | 1.0 |
| land Island (net: other) | 1 | 1.0 |
| cast Fleeting Flight (net: pass) | 1 | 1.0 |
| cast Ambush Wolf (net: pass) | 1 | 1.0 |
| land Mountain (net: pass) | 1 | 1.0 |
| activate Squad Rallier (net: cast) | 1 | 1.0 |
| cast Think Twice (net: pass) | 1 | 1.0 |
| cast Dazzling Angel (net: cast) | 1 | 1.0 |
| cast Erudite Wizard (net: cast) | 1 | 1.0 |
| cast Thrill of Possibility (net: pass) | 1 | 1.0 |
| cast High Fae Trickster (net: cast) | 1 | 1.0 |
| cast Cackling Prowler (net: cast) | 1 | 1.0 |
| cast Crypt Feaster (net: cast) | 1 | 1.0 |
| cast Dwynen's Elite (net: cast) | 1 | 1.0 |
| cast Burst Lightning (net: pass) | 1 | 1.0 |
| cast Armasaur Guide (net: cast) | 1 | 1.0 |
| activate Loot, Exuberant Explorer (net: pass) | 1 | 1.0 |
| cast Quick-Draw Katana (net: pass) | 1 | 1.0 |

## Combat: attacks and blocks that differ

| | departures | mass moved |
|---|---|---|
