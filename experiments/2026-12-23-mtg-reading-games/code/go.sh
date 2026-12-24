# go.sh OUT A B FIRST GAMES
. /private/tmp/claude-501/s/891920145250/scratchpad/hang/env.sh; unset MTG_FLOOR_OFF
W=/private/tmp/claude-501/s/891920145250/scratchpad/watch
$W/target/release/examples/watch "$2" "$3" "$4" "$5" > $W/$1.txt 2> $W/$1.err
