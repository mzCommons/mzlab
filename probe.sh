sw_vers; spctl --status; mkdir -p shots work
dmg=$(find bundle -name '*.dmg' | head -n 1); mkdir vol; hdiutil attach "$dmg" -mountpoint vol -nobrowse -quiet
for k in unsigned adhoc; do
  mkdir -p "work/$k"; ditto vol/mzLab.app "work/$k/mzLab.app"; a="work/$k/mzLab.app"
  [ $k = adhoc ] && codesign --force -s - "$a"
  echo "== $k"; codesign -dvv "$a" 2>&1 | head -12; codesign --verify --deep --strict --verbose=2 "$a"; echo "verify: $?"
  xattr -w com.apple.quarantine "0081;$(printf %x "$(date +%s)");Safari;$(uuidgen)" "$a"
  # as Safari leaves it, for every file of the bundle
  xattr -rw com.apple.quarantine "0081;$(printf %x "$(date +%s)");Safari;$(uuidgen)" "$a"
  spctl -a -vvv -t exec "$a"; echo "spctl: $?"
  open "$a"; echo "open: $?"; sleep 25; screencapture -x "shots/$k.png"; echo "shot: $?"
  pgrep -fl MacOS/mzlab || echo "not running"
  osascript -e 'tell application "System Events" to get value of static texts of windows of process "CoreServicesUIAgent"' 2>&1 | head -5
  log show --last 1m --style compact --predicate 'process == "syspolicyd" OR process == "CoreServicesUIAgent"' 2>/dev/null | grep -iE "mzlab|gatekeeper|prompt|damag|malware|verdict|scan" | tail -25 | cut -c1-300
  pkill CoreServicesUIAgent; pkill -f MacOS/mzlab; sleep 3
done
