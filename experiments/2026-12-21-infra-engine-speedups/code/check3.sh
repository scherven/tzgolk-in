#!/bin/bash
# The final check: today's main (733c09d, with 30 new rules tokens) for both arms, then A to D in check3/. Goes on after a stop.
set -e
E=$(cd "$(dirname "$0")" && pwd); REPO=$(cd "$E/../../../../.." && pwd); PY=/Library/Frameworks/Python.framework/Versions/3.12/bin/python3.12
export BIN=bin3 SRC=-main
$PY "$E/build.py" new 4; $PY "$E/build.py" old 4
exec $PY "$REPO/mtg/tools/engine_check.py" --old "$E/bin3/old" --new "$E/bin3/new" --cards "$E/cards" --out "$E/check3" --threads 10 --steps A,B,C,D
