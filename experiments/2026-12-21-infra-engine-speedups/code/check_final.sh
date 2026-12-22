#!/bin/bash
# The final check: tzgolk/base 14c2535128 with the keyword fix against tzgolk/perf 9da982dc5a, today's main for both, four sets. A to D in check-final/. Goes on after a stop.
set -e
E=$(cd "$(dirname "$0")" && pwd); REPO=$(cd "$E/../../../../.." && pwd); PY=/Library/Frameworks/Python.framework/Versions/3.12/bin/python3.12
export BIN=bin-final SRC=-final
$PY "$E/build.py" new 4; $PY "$E/build.py" old 4
exec $PY "$REPO/mtg/tools/engine_check.py" --old "$E/bin-final/old" --new "$E/bin-final/new" --cards "$E/cards-final" --out "$E/check-final" --threads 10 --steps A,B,C,D
