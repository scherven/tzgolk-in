cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/ori-build && export CARGO_TARGET_DIR=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/target.nosync CARGO_BUILD_JOBS=4 RUSTFLAGS=
for pc in  b27720d8f65ed340672e2429c7c1e56ed922fcc5:14c2535128 afcbf2fd07c3ee4e03119de4aa7707bbfbbc7bd7:0417d8bbf4 a0484c69d1acb9de5e6d073ed61d29298cb99f96:b77e4d0cc4 613646d139285e8f52ede3fabe024c328f669263:f9cca576c2 7087d5b6f33d82358c25e00ded77d388190fef03:05e3f6be26 1d502dfc02d2c161d797478d39c0d3f1d51f32d2:362b0e457d; do
  n=${pc%%:*}; c=${pc##*:}; git checkout -q --detach $n || { echo "$c checkout failed"; continue; }
  if ! nice -n 15 cargo test -j 4 -p phase-parser --lib --no-run > /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/probe-build.log 2>&1; then echo "$c build failed"; continue; fi
  for sz in 5000000 4000000 3500000 3000000 2621440 2300000 2000000 1700000 1400000; do
    if PROBE_STACK=$sz nice -n 15 cargo test -j 4 -p phase-parser --lib -- distribute_cardinality > /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/probe-run.log 2>&1; then last=$sz; else break; fi
  done
  echo "$c smallest passing stack $last"
done
git checkout -q --detach 362b0e457d62a83609667efc6a85b19d36a1d9ea
exit 0
