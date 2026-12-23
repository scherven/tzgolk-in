#!/bin/bash
# Seeds 40000 with the merged engine; the build says so where the counters set by hand for a land from exile aren't there already.
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; . $W/env.sh; cd $W/tree/mtg
f=aky/src/from_aky.rs; cp $f $F/from_aky.keep
python3 - <<'P'
p='aky/src/from_aky.rs'; s=open(p).read(); a='                o.counters = before.objects[was].counters(CounterKind::Any);\n'; assert s.count(a)==1
open(p,'w').write(s.replace(a,'                eprintln!("LAND {} {} -> {}", o.name.text, o.counters, before.objects[was].counters(CounterKind::Any));\n'+a))
P
cargo test --release -p mtg-aky --test games --test boards --no-run > $F/w16.txt 2>&1; echo "built $?"; cp $F/from_aky.keep $f
for n in games boards; do cp "$(grep -o "target.nosync/[^)]*/$n-[0-9a-f]*" $F/w16.txt | tail -1)" $W/$n || exit 1; done
FROM=40000 GAMES=6000 $W/games --include-ignored --nocapture > $F/games-40000.txt 2>&1; echo "games $?"
FROM=40000 BOARDS=6000 $W/boards --include-ignored --nocapture > $F/boards-40000.txt 2>&1; echo "boards $?"
echo done
