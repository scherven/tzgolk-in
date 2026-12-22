#!/bin/bash
# The open tests of mtg/research/bridge2/07-extensibility.md, once the shared lanes have run the queued "ext-*" steps:
#   finish.sh          carries every finished student net to DSK and queues its two arenas (FDN and DSK, 400 deals) on the CPU lane
#   finish.sh show     prints every finished result with paired differences; the rules A-L are in the report's appendix
E=/private/tmp/claude-501/s/742755005323/scratchpad/ext; T=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in || exit 1
[ "$1" = show ] && exec python3.12 "$E/results.py"
for n in keep none keep-noheur none-norm half-norm half; do
  [ -e "$E/st-$n/result.json" ] && [ ! -e "$E/qs-$n.json" ] || continue
  python3.12 "$E/bake_students.py" "$n" && python3.12 $T/tools/lab_queue.py --lane cpu --prio 46 --add "ext-students-$n" -- "{py}" "$E/arenas.py" "$E/qs-$n.json" "{threads}"
done
