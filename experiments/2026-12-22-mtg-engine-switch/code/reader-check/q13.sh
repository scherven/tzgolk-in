#!/bin/bash
# One error by hand: a land played from exile without the counters it had there; which position sees it, or why none does.
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; . $W/env.sh; cd $W/tree/mtg
f=aky/src/from_aky.rs; cp $f $F/from_aky.keep
python3 - <<'P'
p='aky/src/from_aky.rs'; s=open(p).read(); a='                o.counters = before.objects[was].counters(CounterKind::Any);\n'; assert s.count(a)==1
open(p,'w').write(s.replace(a,'                eprintln!("LAND {:?} {} -> {}", o.name, o.counters, before.objects[was].counters(CounterKind::Any));\n'))
P
cargo test --release -p mtg-aky --test reader -- --include-ignored --nocapture > $F/w13.txt 2>&1; echo "reader $?"; grep -c "^LAND" $F/w13.txt; grep "^LAND" $F/w13.txt | sort | uniq -c; grep "positions equal\|differ" $F/w13.txt
cp $F/from_aky.keep $f
