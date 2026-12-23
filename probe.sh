t() { perl -e 'alarm shift; exec @ARGV' "$@"; }
set -x
sw_vers; spctl --status; mkdir -p shots work
dmg=$(find bundle -name '*.dmg' | head -n 1); mkdir vol; hdiutil attach "$dmg" -mountpoint vol -nobrowse -quiet
for k in unsigned adhoc; do
  mkdir -p "work/$k"; ditto vol/mzLab.app "work/$k/mzLab.app"; a="work/$k/mzLab.app"
  [ $k = adhoc ] && t 40 codesign --force -s - "$a"
  echo "== $k"; t 40 codesign -dvv "$a" 2>&1 | head -12; t 40 codesign --verify --deep --strict --verbose=2 "$a"; echo "verify: $?"
  xattr -w com.apple.quarantine "0081;$(printf %x "$(date +%s)");Safari;$(uuidgen)" "$a"
  # as Safari leaves it, for every file of the bundle
  xattr -rw com.apple.quarantine "0081;$(printf %x "$(date +%s)");Safari;$(uuidgen)" "$a"
  t 40 spctl -a -vvv -t exec "$a"; echo "spctl: $?"
  t 40 open "$a"; echo "open: $?"; sleep 25; t 40 screencapture -x "shots/$k.png"; echo "shot: $?"; t 100 swift ocr.swift "shots/$k.png"
  pgrep -fl MacOS/mzlab || echo "not running"
  t 40 log show --last 1m --style compact --predicate 'process == "syspolicyd" OR process == "CoreServicesUIAgent"' 2>/dev/null | grep -iE "mzlab|gatekeeper|prompt|damag|malware|verdict|scan" | tail -25 | cut -c1-300
  pkill CoreServicesUIAgent; pkill -f MacOS/mzlab; sleep 3
done
