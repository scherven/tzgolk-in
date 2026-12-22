#!/bin/bash
# Builds mtg-play of both arms with the state dump (MTG_DUMP), reusing the engine crates of target-units256-share. Only our three crates are new.
set -e
E=$(cd "$(dirname "$0")" && pwd); export CARGO_PROFILE_ITER_DEBUG=none RUSTFLAGS="-Zthreads=8 -Zshare-generics=y" CARGO_TERM_COLOR=never
T=$E/target-units256-share.nosync
for a in old new; do
  if [ -x "$E/bin-dump/$a" ]; then continue; fi
  (cd "$E/$a-dump/mtg" && cargo build --offline -j 4 --profile iter --bin mtg-play --target-dir "$T")
  mkdir -p "$E/bin-dump"; cp "$T/iter/mtg-play" "$E/bin-dump/$a.tmp"; mv "$E/bin-dump/$a.tmp" "$E/bin-dump/$a"
done
