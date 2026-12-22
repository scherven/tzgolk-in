#!/bin/bash
# Dumps the states around the first split of the five games: 6 runs each of old and new. Then jdiff.py names the fields.
E=$(cd "$(dirname "$0")" && pwd); export BIN=bin-dump
for g in "DSK-1-5 53 335" "DSK-1-5 64 277" "DSK-1-6 26 618" "DSK-0-5 57 269" "DSK-0-1 26 222"; do set -- $g
  for b in old new; do for i in 1 2 3 4 5 6; do
    d=$E/diff/d-$1-$2/$b$i; mkdir -p $d; MTG_DUMP=$d:$(($3-1))-$(($3+2)) python3.12 $E/one.py $b $1 $2 $d/log --hash 2 --steps 0
  done; done
done
