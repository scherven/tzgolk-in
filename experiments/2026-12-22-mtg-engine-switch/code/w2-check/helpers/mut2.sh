#!/bin/bash
S=/private/tmp/claude-501/s/891920145250/scratchpad/w2check
while kill -0 $1 2>/dev/null; do sleep 3; done
cd $S && exec python3 mut.py dead_indestructible incoming_neg drop_in_game attacking_off attack_clamped
