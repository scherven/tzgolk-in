S=/private/tmp/claude-501/s/891920145250/scratchpad/together; . $S/env.sh; mkdir -p $S/r3
slots 3 cargo build --release -p mtg-aky --bin aky-play > $S/r3/build.log 2>&1; cp target.nosync/release/aky-play $S/aky3
run() { n=$1; shift; s=$SECONDS; slots 3 /usr/bin/time -l "$@" > $S/r3/$n.log 2> $S/r3/$n.err; echo "exit $? after $((SECONDS-s)) s" >> $S/r3/$n.log; }
run floors $S/aky3 check floors
run leaks $S/aky3 check leaks --games 300 --threads 3
run replay $S/aky3 check replay --games 300 --threads 3
run sound $S/aky3 check sound --games 5000 --seed 5000000 --threads 3
run rules $S/aky3 check rules --games 300 --boards 1000 --seed 700000 --threads 3
run enc $S/aky3 check encoder --games 200 --seed 710000 --threads 3
MTG_COMBAT_OBS=1 run encobs $S/aky3 check encoder --games 200 --seed 720000 --threads 3
echo done
