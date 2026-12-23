kill $SSH_AGENT_PID 2>/dev/null
cd /private/tmp/claude-501/s/891920145250/scratchpad/critic-patches/ws/mtg
CARGO_TARGET_DIR=$PWD/target cargo test --release -p mtg-aky --test boards --test games --no-run -j 4 > ../../wsbuild.log 2>&1; echo $? >> ../../wsbuild.log
