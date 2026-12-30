STAYS=$1; A=x64; [ "$(uname -m)" = arm64 ] && A=aarch64
sw_vers; REPO=$PWD; cd "$RUNNER_TEMP"; LOG=~/Library/Logs/com.pais.handy/handy.log
NEW=$REPO/src-tauri/target/release/bundle/macos/Vozerio.app
tiles() { osascript -e 'tell application "System Events" to tell process "Dock"
set r to {}
repeat with l in lists
repeat with e in UI elements of l
try
set end of r to (name of e) & "=" & (value of attribute "AXIsApplicationRunning" of e)
end try
end repeat
end repeat
return r
end tell' 2>&1; }
vt() { tiles | tr ',' '\n' | grep -E "Vozerio|Handy" | tr '\n' ' '; }
count() { pgrep -f 'MacOS/handy$' | wc -l | tr -d ' '; }
main() { pgrep -f 'MacOS/handy$' | head -1; }
coal() { lsappinfo list | grep -A9 -E '^ *[0-9]+\) "Vozerio" ' | grep -oE 'coalition: [0-9]+' | tr '\n' ' '; }
look() { echo "=== $1 $(date +%T) procs=$(count) $(coal) dock:$(vt)"; ps -axo pid,ppid,command | grep -E 'MacOS/handy( |$)' | grep -v 'grep\|--transcribe'; ls -d /Applications/{Handy,Vozerio}.app 2>/dev/null; }
wclose() { osascript -e "tell application \"System Events\" to tell (first process whose unix id is $(main)) to click (first button of window 1 whose subrole is \"AXCloseButton\")" >/dev/null 2>&1 || echo "close failed"; }
for i in 1 2 3 4 5; do curl -fsSL -o old.tgz https://github.com/Abel-Odorico/handy-afos/releases/download/abel-v0.10.3022/Vozerio_$A.app.tar.gz && break; sleep 10; done; mkdir o && tar xzf old.tgz -C o
D="$HOME/Library/Application Support/com.pais.handy"; mkdir -p "$D/models"
cp -R o/Vozerio.app /Applications/Vozerio.app; open /Applications/Vozerio.app; sleep 14; kill $(main); sleep 3
curl -fsSL -o "$D/models/moonshine-tiny-Q8_0.gguf" https://huggingface.co/handy-computer/moonshine-tiny-gguf/resolve/main/moonshine-tiny-Q8_0.gguf
SYS="/Library/Application Support/com.apple.TCC/TCC.db"; USR="$HOME/Library/Application Support/com.apple.TCC/TCC.db"
sudo sqlite3 "$SYS" "INSERT OR REPLACE INTO access(service,client,client_type,auth_value,auth_reason,auth_version,flags) VALUES('kTCCServiceAccessibility','com.pais.handy',0,2,4,1,0),('kTCCServiceListenEvent','com.pais.handy',0,2,4,1,0),('kTCCServicePostEvent','com.pais.handy',0,2,4,1,0);"
sqlite3 "$USR" "INSERT OR REPLACE INTO access(service,client,client_type,auth_value,auth_reason,auth_version,flags) VALUES('kTCCServiceMicrophone','com.pais.handy',0,2,2,1,0);"
sudo pkill tccd; sleep 2

FAIL=0; res() { [ "$2" = "$3" ] && echo "PASS $1 ($2)" || { echo "FAIL $1: got $2, want $3"; FAIL=1; }; }
swiftc -suppress-warnings -o watch $REPO/scripts/tmp-watch.swift
flips() { # opens the app and shows how often it left and entered the Dock
  pkill -9 -f MacOS/handy; sleep 2; rm -rf /Applications/Vozerio.app /tmp/com_pais_handy_si.sock; cp -R "$1" /Applications/Vozerio.app
  # macOS ends the first start after the file changes identity: warm up.
  for i in 1 2 3; do open /Applications/Vozerio.app; sleep 12; [ "$(count)" = 1 ] && break; echo "start $i ended by itself"; done
  kill $(main); sleep 3; killall Dock; sleep 5; echo "dock before: $(vt)"
  lsappinfo listen +all forever > ls.txt 2>&1 & L=$!; ./watch 16 > w.txt & W=$!; sleep 1; open /Applications/Vozerio.app; wait $W; kill $L
  cat w.txt; grep "TypeChanged" ls.txt | grep -oE 'time=[^ ]+|"ApplicationType"="[A-Za-z]+"|affectedASN="[A-Za-z ]+"' | paste - - - ; grep "TypeChanged" ls.txt | grep -c BackgroundOnly\",; }
echo "##### 0.10.3022"; flips o/Vozerio.app; look "3022 open"; O=$(grep -c "prohibited" w.txt); echo "3022 left the Dock $O times (seen)"
echo "##### NEW"; flips $NEW; look "new open"; res "new is open" "$(count)" 1; res "new never leaves the Dock at start" "$(grep -c TypeChanged ls.txt)" 0; ls -t ~/Library/Logs/DiagnosticReports | head -5; F=$(ls -t ~/Library/Logs/DiagnosticReports/*handy* 2>/dev/null | head -1); [ -n "$F" ] && head -c 2500 "$F"
echo "focus: $(osascript -e 'tell application "System Events" to get name of first process whose frontmost is true')"; echo "windows on screen:"; osascript -e "tell application \"System Events\" to get {name, size, position} of windows of (first process whose unix id is $(main))"
screencapture -x c.png && sips -s format jpeg -s formatOptions 40 -Z 1200 c.png --out c.jpg >/dev/null; echo SHOT; base64 -i c.jpg | fold -w 200; echo ENDSHOT
WANT=false; [ "$STAYS" -le "$(sw_vers -productVersion | cut -d. -f1)" ] && WANT=true
for i in 1 2; do P=$(main); wclose; sleep 4; look "window closed"; res "icon after closing" "$(vt | grep -o 'Vozerio=[a-z]*' | head -1)" Vozerio=$WANT; open /Applications/Vozerio.app; sleep 4; look reopened; res "same process" "$(main)" "$P"; res "one icon reopened" "$(vt | grep -o true | wc -l | tr -d ' ')" 1; done
grep -aiE "error|panic" $LOG | tail -5
exit $FAIL
