kill $SSH_AGENT_PID 2>/dev/null
C=./crit/target/dbg/crit; cp $C ./crit-dbg; C=./crit-dbg
$C walk rnd 1200 0 2 12 > walk-rnd-dbg.txt 2> walk-rnd-dbg.err
ROUGH=1 $C walk fdn 1500 200000 2 6 > walk-fdn-dbg2.txt 2> walk-fdn-dbg2.err
$C boards 15000 400000 2 5 > boards-dbg.txt 2> boards-dbg.err
echo done > dbgruns.done
