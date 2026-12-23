. /private/tmp/claude-501/s/891920145250/scratchpad/together/env.sh
# t.sh N LOG cargo-test-args...
n=$1; log=$2; shift 2
slots $n cargo test --release -p mtg-aky "$@" > $S/$log.log 2>&1; echo "exit $?" >> $S/$log.log
