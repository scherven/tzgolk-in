#!/bin/bash
# The second check: put the changes of fix_sources.py into both arms, build both with setting.json into bin2/, then A to D in check2/. Goes on after a stop.
set -e
E=$(cd "$(dirname "$0")" && pwd); REPO=$(cd "$E/../../../../.." && pwd); PY=/Library/Frameworks/Python.framework/Versions/3.12/bin/python3.12
$PY "$E/fix_sources.py"
export BIN=bin2
$PY "$E/build.py" new 4; $PY "$E/build.py" old 4
exec $PY "$REPO/mtg/tools/engine_check.py" --old "$E/bin2/old" --new "$E/bin2/new" --cards "$E/cards" --out "$E/check2" --threads 10 --steps A,B,C,D
