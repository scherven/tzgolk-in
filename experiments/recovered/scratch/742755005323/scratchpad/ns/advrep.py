import sys
sys.path.insert(0, '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
from pathlib import Path
import net_study as S, net_study_adv as V
S.OUT = Path('/private/tmp/claude-501/s/742755005323/scratchpad/ns/out')
V.report(["adv-planted", "adv-nothing"], 0.02); V.report(["adv-planted", "adv-nothing"], 0.1)
