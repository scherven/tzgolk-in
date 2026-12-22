from pathlib import Path
p = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/research/bridge2/04-net-study.md')
s = p.read_text()
row = "| 5. Better inputs |"
assert s.count(row) == 1 and "| 6. Fight facts" not in s
s = s.rstrip("\n") + """
| 6. Fight facts or bytes (asked for at 19:42) | If a net that is told what the fight does (who dies, damage stopped) beats a net that gets the bytes of both creatures by more than the paired interval, feed the facts. If not, the bytes are enough. If six times the training or a bigger net closes the gap for the bytes, the facts only save time |
| 7. The size of the next policy step | The net that learns more, from the same games, about which move beats c08's average choice is the better one to train on, whatever its value error says |

Rule 6 was fixed before its runs but written here at 20:05, when the block rows had been read and the attack rows, the longer runs and all rows of rule 7 had not.
"""
p.write_text(s)
