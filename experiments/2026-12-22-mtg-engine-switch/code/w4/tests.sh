#!/bin/bash
# tests.sh: tests/game.rs whole and the unit tests of check and game
export DECKS=/private/tmp/claude-501/s/891920145250/scratchpad/w4game/decks-clean.jsonl
. /private/tmp/claude-501/s/891920145250/scratchpad/w4fin/env.sh
$SL 1 cargo test --release -p mtg-aky --test game -- --include-ignored --test-threads 1 2>&1 | grep -v "^\s*Compiling\|Blocking" | tail -40
$SL 1 cargo test --release -p mtg-aky --lib -- --include-ignored --test-threads 1 check:: game:: 2>&1 | grep -v "^\s*Compiling\|Blocking" | tail -40
