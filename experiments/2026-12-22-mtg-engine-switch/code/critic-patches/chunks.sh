kill $SSH_AGENT_PID 2>/dev/null
for c in 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14; do a=$((200000+c*100)); ROUGH=1 perl -e 'alarm 90; exec @ARGV' ./crit-dbg2 walk fdn 100 $a 2 6 > c-$a.txt 2> c-$a.err; echo "$a $? $(grep -c 'of 100' c-$a.err)"; done > chunks.out
./crit-dbg2 boards 8000 400000 2 5 > boards-dbg.txt 2> boards-dbg.err
echo done > chunks.done
