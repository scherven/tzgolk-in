# the whole once more on main after the five pieces of advice were cut
S=/private/tmp/claude-501/s/891920145250/scratchpad/together; . $S/env.sh; mkdir -p $S/r8 $S/puz-phase8
while [ $(wc -l < $S/plants.jsonl) -lt 18 ]; do sleep 5; done
git rev-parse --short HEAD > $S/r8/commit; git diff HEAD --stat -- aky ai room ../selfplay puzzles >> $S/r8/commit
slots 1 cargo build --release -p mtg-aky --bin aky-play > $S/r8/build.log 2>&1; cp target.nosync/release/aky-play $S/aky8
run() { n=$1; shift; s=$SECONDS; slots 1 "$@" > $S/r8/$n.log 2> $S/r8/$n.err; echo "exit $? after $((SECONDS-s)) s" >> $S/r8/$n.log; }
run ref $S/aky8 check sound --games 200 --seed 1 --threads 1
run floors $S/aky8 check floors
run golden $S/aky8 check golden --games 400
export RUST_TEST_THREADS=1
run all cargo test --release -p mtg-aky --no-fail-fast -- --include-ignored
slots 1 cargo build --release -p mtg-ai --bin mtg > $S/r8/phb.log 2>&1; cp target.nosync/release/mtg $S/mtg-phase8
for f in floor flash easy medium hard open; do run puz-$f $S/mtg-phase8 puzzles --format set:FDN --file puzzles/$f.json --agents floor --runs 3 --out-dir $S/puz-phase8/$f; done
k=0; for b in random bot:heuristic bot:floor bot:floor_random; do k=$((k+1)); run sound$k $S/aky8 check sound --games 5000 --seed $((5100000+k*10000)) --pairs $b/$b --threads 1; done
run sound0 $S/aky8 check sound --games 5000 --seed 5000000 --threads 1
run leaks $S/aky8 check leaks --games 300 --seed 8000 --threads 1
run replay $S/aky8 check replay --games 300 --seed 8000 --threads 1
run net $S/aky8 arena --a "net:$PWD/data.nosync/runs/play-steps/nets/i00080.safetensors^4@1" --b bot:floor --deals 500 --seed 6000000 --threads 1 --quiet --results $S/r8/net.jsonl
for b in bot:floor bot:floor_random; do for n in 20 2020; do slots 1 /usr/bin/time -l $S/aky8 arena --a $b --b $b --deals $n --seed 31 --threads 1 --quiet --once 2>&1 >/dev/null | awk -v t="$b aky8 $n" '/instructions/{print t, $1}'; done; done > $S/r8/instructions.txt
run rules $S/aky8 check rules --games 300 --boards 1000 --seed 700000 --threads 1
echo done
