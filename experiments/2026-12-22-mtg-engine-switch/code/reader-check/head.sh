# The committed state of the crates into a tree of mine: head.sh tree|plant
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; T=$W/$1; mkdir -p $W/head && rm -rf $W/head/*
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in && git rev-parse HEAD > $W/base.txt && git archive HEAD mtg/aky mtg/ai mtg/room mtg/ENGINE_SWITCH.md mtg/Cargo.toml mtg/Cargo.lock mtg/built_from.rs | tar -x -C $W/head
for d in aky ai room; do rsync -rc --delete --exclude 'target*' $W/head/mtg/$d/ $T/mtg/$d/; done
for f in ENGINE_SWITCH.md Cargo.toml Cargo.lock built_from.rs; do rsync -c $W/head/mtg/$f $T/mtg/$f; done
