#!/bin/bash
# After check2.sh: builds the cancel mode for both arms (the engine crates are there already) and compares.
set -e
E=$(cd "$(dirname "$0")" && pwd); PY=/Library/Frameworks/Python.framework/Versions/3.12/bin/python3.12
if [ ! -x "$E/bin-cancel/old" ] || [ ! -x "$E/bin-cancel/new" ]; then $PY "$E/cancel_sources.py"; fi
export BIN=bin-cancel SRC=-cancel
$PY "$E/build.py" new 4; $PY "$E/build.py" old 4
exec $PY "$E/cancel_run.py"
