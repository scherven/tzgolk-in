#!/bin/bash
# Download 17Lands public datasets (CC BY 4.0, https://www.17lands.com/public_datasets)
# into data.nosync/17lands/. One file at a time with a pause between files;
# partial downloads resume (curl -C -); finished files are skipped, so rerun
# freely. Only the bulk file host is used, never the 17Lands API.
#   tools/fetch-17lands.sh FDN DSK KTK KHM
set -uo pipefail
MTG="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$MTG/data.nosync/17lands"
B=https://data.17landscapes.com/analysis_data
mkdir -p "$OUT"
fetch() {  # url
  local f="$OUT/$(basename "$1")"
  [ -s "$f" ] && { echo "have $(basename "$f")"; return; }
  # a 404 (set/format not published) is skipped quietly
  code=$(curl -s -o /dev/null -w '%{http_code}' -I "$1")
  if [ "$code" != 200 ]; then echo "skip $(basename "$f") ($code)"; sleep 1; return; fi
  echo "get  $(basename "$f")"
  if curl -fsSL -C - --retry 3 --retry-delay 20 -o "$f.part" "$1"; then mv "$f.part" "$f"; else echo "FAILED $(basename "$f") (rerun to resume)"; fi
  sleep 3
}
for u in helper_files/replay_dtypes.py cards/cards.csv cards/abilities.csv; do fetch "$B/$u"; done
for set in "$@"; do
  for fmt in PremierDraft TradDraft Sealed TradSealed; do
    for kind in draft game replay; do
      fetch "$B/${kind}_data/${kind}_data_public.$set.$fmt.csv.gz"
    done
  done
done
echo done
du -sh "$OUT"
