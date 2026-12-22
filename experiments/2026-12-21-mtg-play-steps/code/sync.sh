#!/bin/bash
# Copies the working tree's mtg and selfplay sources here, to build them against
# the engine version of the bridge2 study (phase 996879e820, in
# mtg/phase-wt.nosync/bridge2) while mtg/phase.nosync moves on.
#   mtg/data.nosync/lab/build/sync.sh && cd mtg/data.nosync/lab/build/mtg && nice cargo build --profile iter --bin mtg-play -j 4
set -e
B="$(cd "$(dirname "$0")" && pwd)"; R="$(cd "$B/../../../.." && pwd)"
rsync -a --delete "$R/mtg/ai/" "$B/mtg/ai/"
rsync -a --delete "$R/mtg/room/" "$B/mtg/room/"
rsync -a --delete --exclude target --exclude 'target*' --exclude '*.nosync' --exclude toy "$R/selfplay/" "$B/selfplay/"
rsync -a "$R/mtg/rust-toolchain.toml" "$B/mtg/"
# Cargo does not load the engine through the phase.nosync link, so name it in full.
sed "s#path = \"phase.nosync/#path = \"$R/mtg/phase-wt.nosync/bridge2/#" "$R/mtg/Cargo.toml" > "$B/mtg/Cargo.toml.new"
cmp -s "$B/mtg/Cargo.toml.new" "$B/mtg/Cargo.toml" && rm "$B/mtg/Cargo.toml.new" || mv "$B/mtg/Cargo.toml.new" "$B/mtg/Cargo.toml"
[ -f "$B/mtg/Cargo.lock" ] || cp "$R/mtg/Cargo.lock" "$B/mtg/Cargo.lock"
rsync -a "$R/mtg/.cargo/config.toml" "$B/mtg/.cargo/"
