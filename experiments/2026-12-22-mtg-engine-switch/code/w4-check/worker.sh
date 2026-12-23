# takes jobs (NN-name.sh) from q/ one after the other while it holds its slot; ends after 240 s without one
Q=/private/tmp/claude-501/s/891920145250/scratchpad/w4check
idle=0
while [ $idle -lt 240 ]; do
  j=$(ls $Q/q | grep "\.sh$" | head -1)
  if [ -n "$j" ] && mv $Q/q/$j $Q/qd/$j 2>/dev/null; then
    idle=0; echo "$(date +%T) start $j"; bash $Q/qd/$j > $Q/qd/${j%.sh}.out 2>&1; echo "$(date +%T) end $j $?"
  else sleep 3; idle=$((idle+3)); fi
done
