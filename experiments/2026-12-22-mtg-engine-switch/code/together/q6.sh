S=/private/tmp/claude-501/s/891920145250/scratchpad/together; . $S/env.sh; mkdir -p $S/r6
A=$S/aky6
run() { n=$1; shift; s=$SECONDS; slots 3 "$@" > $S/r6/$n.log 2> $S/r6/$n.err; echo "exit $? after $((SECONDS-s)) s" >> $S/r6/$n.log; }
run floors $A check floors
run leaks $A check leaks --games 1000 --seed 8000 --threads 3
run replay $A check replay --games 1000 --seed 9000 --threads 3
run sound $A check sound --games 5000 --seed 5000000 --threads 3
run rules $A check rules --games 300 --boards 1000 --seed 700000 --threads 3
export RUST_TEST_THREADS=3
run all cargo test --release -p mtg-aky --no-fail-fast -- --include-ignored
GAMES=3000 FROM=90000 run games cargo test --release -p mtg-aky --test games -- --include-ignored --nocapture
BOARDS=400 FROM=3600 run boards cargo test --release -p mtg-aky --test floor -- --include-ignored --nocapture random_boards
echo done
