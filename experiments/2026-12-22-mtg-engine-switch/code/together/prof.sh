S=/private/tmp/claude-501/s/891920145250/scratchpad/together; . $S/env.sh
for b in bot:floor_random bot:floor random; do slots 1 bash $S/prof_in.sh ${A:-$S/aky4} $b 200000 $S/prof-$(echo $b | tr -d ':').txt; done; echo done
