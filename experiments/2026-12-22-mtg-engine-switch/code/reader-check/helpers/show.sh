W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; . $W/env.sh
n=$1; shift
for g in "$@"; do echo "##### $g"; GAME=$g $W/games --include-ignored --nocapture > $W/one.txt 2>&1; grep "^  turn\|^->\|^     " $W/one.txt | grep -Ev "^ *[0-9]+  " | sed 's/activate Soulstone Sanctuary: {T}: Add {C}.", //; s/This land becomes a 3.*still a land/ANIMATE/' | cut -c1-${CUT:-420} | tail -$n; sed -n '/^game/,/^note/p' $W/one.txt | grep -v "^note" | cut -c1-700; done
