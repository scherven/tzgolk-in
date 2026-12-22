# Self-play collect speed, mode 1 (steps) vs mode 4 (floor), same net, from mtg/.
# Mode-4 copy of i00080: i00080 with metadata mode=4.
S=${S:-/tmp/collect-speed}; mkdir -p $S
for m in 1 4; do rm -rf $S/tp$m; N=data.nosync/runs/play-steps/nets/i00080.safetensors
  [ $m = 4 ] && N=data.nosync/floor/i00080-mode4.safetensors
  /usr/bin/time -f "mode $m %e s" ./target.nosync/iter/mtg-play.exe collect --net $N --out $S/tp$m --games 400 --threads 14 --lanes 64 --temp 1 >/dev/null
done
