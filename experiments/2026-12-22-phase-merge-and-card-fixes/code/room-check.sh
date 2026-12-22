#!/bin/bash
# Play check: 50 rooms (600 games) per set and arm. Resumable: set_check.py skips a format that has its summary.
kill $SSH_AGENT_PID 2>/dev/null
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in || exit 1
O=mtg/data.nosync/ori-check; T=$O/room-ws/target/iter; B=mtg/target.nosync/release
[ -x $T/room ] && [ -x $T/mtg-17l ] || { echo "no fix build"; exit 3; }
run() { nice -n 15 python3.12 mtg/tools/set_check.py --rooms 50 --threads 4 "$@"; r=$?; [ $r -ne 0 ] && rc=$r; }
# the night job sets MTG_PHASE to old card data, which the new programs cannot read
unset MTG_PHASE MTG_FORMAT MTG_DRAFT_POOLS MTG_BAN_FILE
rc=0
echo "=== fix branch, still-unsupported cards banned"; run --out $O/rooms-fix --bin $T/room --names-bin $T/mtg-17l set:ORI set:FDN set:DSK
echo "=== fix branch, nothing banned";                  run --out $O/rooms-fix-noban --allow-unsupported --bin $T/room --names-bin $T/mtg-17l set:ORI set:DSK
echo "=== base b0bbee8ebc";                             run --out $O/rooms-base --bin $B/room --names-bin $B/mtg-17l set:ORI set:FDN set:DSK
# set_check.py exits 0 even when a format failed, so check for the summaries
for f in rooms-fix/set-{ORI,FDN,DSK} rooms-fix-noban/set-{ORI,DSK} rooms-base/set-{ORI,FDN,DSK}; do [ -s $O/$f.json ] || { echo "missing $f.json"; rc=4; }; done
echo "DONE rc=$rc"; exit $rc
