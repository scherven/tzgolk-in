# under slots: runs the arena and samples it.  prof_in.sh PROGRAM BOT DEALS OUT
"$1" arena --a $2 --b $2 --deals $3 --seed 77 --threads 1 --quiet --once > /dev/null 2>&1 & pid=$!
sleep 5; sample $pid 15 1 -mayDie -file $4 > /dev/null 2>&1; kill $pid; wait $pid 2>/dev/null
