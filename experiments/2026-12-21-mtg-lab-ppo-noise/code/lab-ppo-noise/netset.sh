# Copied verbatim from mtg/data.nosync/lab/ppo-noise/netset.sh on 2026-12-21 (uncommitted) for the experiment record.
#!/bin/bash
# Everything measured for one net on its own games: gradients, real updates,
# what they gain on other games, and how far the averaged gradient carries.
# Run it inside the gpu lane (about 4 minutes for 5,000 games). Finished parts
# are skipped, so it can be run again.
# usage: netset.sh NAME NET DATA LAST-CHUNK
set -e
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in
PY=/Library/Frameworks/Python.framework/Versions/3.12/bin/python3.12
O=mtg/data.nosync/lab/ppo-noise; A="--data $3 --net $2 --chunks 0-$4"
$PY mtg/tools/ppo_noise.py parity $A
$PY mtg/tools/ppo_noise.py grads $A --variants gae0.8,gae0.0,gae0.5,gae0.95,gae1.0,ent --full gae0.8 --out $O/g-$1
$PY mtg/tools/ppo_steps.py update $A --out $O/upd-$1
$PY mtg/tools/ppo_steps.py heldout $A --out $O/upd-$1
$PY mtg/tools/ppo_steps.py scan $A --hold 1 --scales 1,3,6 --out $O/upd-$1
$PY $O/make_dir.py $O/g-$1 gae0.8 $O/dir-$1
$PY mtg/tools/ppo_steps.py scan $A --hold 1 --scales 0.03,0.06,0.1,0.2 --out $O/dir-$1
$PY mtg/tools/ppo_noise.py stats --out $O/g-$1
$PY mtg/tools/ppo_noise.py worth --out $O/g-$1
