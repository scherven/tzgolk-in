#!/bin/bash
# Can Xcode's llvm-profdata read a profile written by this nightly? (a tiny program; run when the compiler is free)
cd /private/tmp/claude-501/s/742755005323/scratchpad/engine/pgo || exit 1
T=nightly-2026-11-19
rm -rf raw; mkdir raw
rustc +$T -O -Cprofile-generate=$PWD/raw t.rs -o t-gen && ./t-gen && ls -la raw && xcrun llvm-profdata merge -o t.profdata raw/*.profraw && xcrun llvm-profdata show t.profdata | head && rustc +$T -O -Cprofile-use=$PWD/t.profdata t.rs -o t-use && ./t-use
ls $(rustc +$T --print sysroot)/lib/rustlib/aarch64-apple-darwin/bin 2>/dev/null
