STAYS=$1; A=x64; [ "$(uname -m)" = arm64 ] && A=aarch64
sw_vers; REPO=$PWD; cd "$RUNNER_TEMP"; LOG=~/Library/Logs/com.pais.handy/handy.log
NEW=$REPO/src-tauri/target/debug/bundle/macos/Vozerio.app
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
logs() { grep -aE "Older copies|Renamed|Trying the name|Keeping the name|login item|asking macOS|did not open|socket did" $LOG | tail -6; }
# What Tauri's restart does: spawned by the copy that ends, so its parent becomes 1.
update() { rm -rf "$1"; cp -R $NEW "$1"; kill $(main); sleep 1; ( nohup "$1/Contents/MacOS/handy" >/dev/null 2>&1 & ); }
for name in Vozerio Handy; do
  pkill -9 -f MacOS/handy; sleep 1; rm -rf /Applications/{Handy,Vozerio}.app /tmp/com_pais_handy_si.sock; cp -R o/Vozerio.app /Applications/Vozerio.app
  open /Applications/Vozerio.app; sleep 14
  [ $name = Handy ] && { kill $(main); sleep 2; mv /Applications/Vozerio.app /Applications/Handy.app; open /Applications/Handy.app; sleep 1; }
  B=$(coal); look "$name: before"; update /Applications/$name.app; sleep 40; look "$name: after"; logs
  res "$name one process" "$(count)" 1
  res "$name one icon" "$(vt | grep -o true | wc -l | tr -d ' ')" 1
  [ "$(coal)" != "$B" ] && echo "PASS $name new coalition" || { echo "FAIL $name same coalition"; FAIL=1; }
  res "$name file" "$(ls -d /Applications/{Handy,Vozerio}.app 2>/dev/null)" /Applications/Vozerio.app
done
WANT=false; [ "$STAYS" -le "$(sw_vers -productVersion | cut -d. -f1)" ] && WANT=true
for i in 1 2; do P=$(main); wclose; sleep 4; look "window closed"; res "icon after closing" "$(vt | grep -o 'Vozerio=[a-z]*' | head -1)" Vozerio=$WANT; open /Applications/Vozerio.app; sleep 4; look reopened; res "same process" "$(main)" "$P"; res "one icon reopened" "$(vt | grep -o true | wc -l | tr -d ' ')" 1; done
echo windows: $(osascript -e "tell application \"System Events\" to count windows of (first process whose unix id is $(main))")
kill $(main); sleep 5; res "quit" "$(count)" 0
/Applications/Vozerio.app/Contents/MacOS/handy >/dev/null 2>&1 & T=$!; sleep 15; res "from a terminal stays" "$(main)" "$T"
/Applications/Vozerio.app/Contents/MacOS/handy --toggle-transcription; sleep 3; res "remote flag keeps one" "$(count)" 1
exit $FAIL
