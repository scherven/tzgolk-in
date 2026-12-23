# The others' newer files into my tree: all but those I am changing.
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/aky; T=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1/tree/mtg/aky
rsync -a --exclude target --exclude 'target*' --exclude src/cards.rs --exclude src/from_aky.rs --exclude src/from_phase.rs --exclude src/view.rs --exclude tests/boards.rs --exclude tests/games.rs --exclude tests/reader.rs --exclude tests/positions.json --exclude tests/walk $R/ $T/
