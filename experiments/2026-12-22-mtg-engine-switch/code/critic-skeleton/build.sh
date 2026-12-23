#!/bin/bash
# Builds mtg-play from before and after 6cb02bb in a copy of the sources.
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in; S=/private/tmp/claude-501/s/891920145250/scratchpad/critic-aky
mkdir -p $S/src $S/bin
one() {
  cd $R; git archive $1 mtg/Cargo.toml mtg/Cargo.lock mtg/rust-toolchain.toml mtg/.cargo mtg/ai mtg/room selfplay 2>$S/arch.err | tar x -C $S/src || true
  find $S/src/mtg/ai $S/src/mtg/room $S/src/selfplay -name "*.rs" -exec touch {} +
  [ -e $S/src/mtg/phase.nosync ] || ln -s $R/mtg/phase.nosync $S/src/mtg/phase.nosync
  cd $S/src/mtg && CARGO_TARGET_DIR=$S/target nice -n 5 cargo build --release -p mtg-ai --bin mtg-play -j 4 && cp $S/target/release/mtg-play $S/bin/mtg-play-$2
}
one 6cb02bb^ before
one 6cb02bb after
echo DONE
