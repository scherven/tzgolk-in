kill $SSH_AGENT_PID 2>/dev/null
( time ./crit-dbg2 det fdn 600 0 1 ) > det-fdn-dbg.txt 2>&1
( time ./crit-dbg2 det rnd 600 0 1 ) > det-rnd-dbg.txt 2>&1
( time ./crit-dbg2 pay 40000 700000 1 all ) > pay-all-dbg.txt 2>&1
( time ./crit-dbg2 pay 40000 800000 1 fdn ) > pay-fdn-dbg.txt 2>&1
echo done > dbg2.done
