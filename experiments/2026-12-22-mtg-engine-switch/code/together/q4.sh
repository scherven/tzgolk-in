S=/private/tmp/claude-501/s/891920145250/scratchpad/together; . $S/env.sh; mkdir -p $S/r4
slots 3 cargo build --release -p mtg-aky --bin aky-play > $S/r4/build.log 2>&1; cp target.nosync/release/aky-play $S/aky4
run() { n=$1; shift; s=$SECONDS; slots 3 /usr/bin/time -l "$@" > $S/r4/$n.log 2> $S/r4/$n.err; echo "exit $? after $((SECONDS-s)) s" >> $S/r4/$n.log; }
run floors $S/aky4 check floors
k=0; for b in random bot:heuristic bot:floor bot:floor_random; do k=$((k+1)); run sound$k $S/aky4 check sound --games 5000 --seed $((5100000+k*10000)) --pairs $b/$b --threads 3; done
run golden $S/aky4 check golden --games 400
export RUST_TEST_THREADS=3
s=$SECONDS; slots 3 cargo test --release -p mtg-aky --no-fail-fast -- --include-ignored > $S/r4/all.log 2>&1; echo "exit $? after $((SECONDS-s)) s" >> $S/r4/all.log
echo done
