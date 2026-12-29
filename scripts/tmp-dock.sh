A=x64; [ "$(uname -m)" = arm64 ] && A=aarch64
sw_vers; /usr/bin/profiles status -type enrollment
REPO=$PWD; cd "$RUNNER_TEMP"
swiftc -suppress-warnings -o press $REPO/scripts/press.swift
curl -fsSL -o old.tgz https://github.com/Abel-Odorico/handy-afos/releases/download/abel-v0.10.3018/Vozerio_$A.app.tar.gz && mkdir o && tar xzf old.tgz -C o
D="$HOME/Library/Application Support/com.pais.handy"; mkdir -p "$D/models"
curl -fsSL -o "$D/models/moonshine-tiny-Q8_0.gguf" https://huggingface.co/handy-computer/moonshine-tiny-gguf/resolve/main/moonshine-tiny-Q8_0.gguf
look() { echo "=== $1 $(date +%T)"; ls -d /Applications/{Handy,Vozerio}.app 2>/dev/null; ps -axo pid,ppid,stat,etime,command | grep -E 'MacOS/handy( |$)' | grep -v 'grep\|--transcribe'; lsappinfo visibleProcessList; }
count() { pgrep -f 'MacOS/handy$' | wc -l | tr -d ' '; }
quit() { osascript -l JavaScript -e "ObjC.import('AppKit'); \$.NSRunningApplication.runningApplicationWithProcessIdentifier($1).terminate"; }
old() { pkill -9 -f MacOS/handy; sleep 1; rm -rf /Applications/Handy.app /Applications/Vozerio.app /tmp/com_pais_handy_si.sock; cp -R o/Vozerio.app /Applications/Handy.app; }
H=/Applications/Handy.app/Contents/MacOS/handy
three() { old; for i in 1 2 3; do rm -f /tmp/com_pais_handy_si.sock; $H >/dev/null 2>&1 & sleep 5; done; sleep 4; look "three old copies open"; }
LOG=~/Library/Logs/com.pais.handy/handy.log
old; open /Applications/Handy.app; sleep 14; quit $(pgrep -f 'MacOS/handy$'); sleep 3
S="$D/settings_store.json"
SYS="/Library/Application Support/com.apple.TCC/TCC.db"; USR="$HOME/Library/Application Support/com.apple.TCC/TCC.db"
sudo sqlite3 "$SYS" "INSERT OR REPLACE INTO access(service,client,client_type,auth_value,auth_reason,auth_version,flags) VALUES('kTCCServiceAccessibility','com.pais.handy',0,2,4,1,0),('kTCCServiceListenEvent','com.pais.handy',0,2,4,1,0),('kTCCServicePostEvent','com.pais.handy',0,2,4,1,0);"
sqlite3 "$USR" "INSERT OR REPLACE INTO access(service,client,client_type,auth_value,auth_reason,auth_version,flags) VALUES('kTCCServiceMicrophone','com.pais.handy',0,2,2,1,0);"
sudo pkill tccd; sleep 2
python3 - "$S" <<'P'
import json,sys
p=sys.argv[1]; d=json.load(open(p)); s=d["settings"]
s.update(onboarding_completed=True, selected_model="moonshine-tiny-Q8_0", spoken_languages=["en"], update_checks_enabled=True, app_language="en", autostart_enabled=True)
json.dump(d,open(p,"w"))
P
if [ "$1" = published ]; then
  three; ./press $(pgrep -f 'MacOS/handy$' | tail -1) "Update and restart"; sleep 25; look "PUBLISHED: after a real update from three copies"
  exit 0
fi
NEW=$REPO/src-tauri/target/debug/bundle/macos/Vozerio.app
FAIL=0
check() { sleep 1; look "$1"; [ "$(count)" = 1 ] && [ ! -d /Applications/Handy.app ] && [ -d /Applications/Vozerio.app ] && echo "PASS $1" || { echo "FAIL $1"; FAIL=1; }; grep -a "Older copies\|Renamed\|Keeping the name\|login item" $LOG | tail -4; }
update() { quit $1; sleep 1; rm -rf /Applications/Handy.app; cp -R $NEW /Applications/Handy.app; $H >/dev/null 2>&1 & }
three; update $(pgrep -f 'MacOS/handy$' | tail -1); sleep 32; check "update from three healthy copies"
three; P=$(pgrep -f 'MacOS/handy$'); set -- $P; kill -STOP $1 $2; update $3; sleep 38; check "update with two hung copies"
N=/Applications/Vozerio.app/Contents/MacOS/handy
P=$(pgrep -f 'MacOS/handy$'); $N >/dev/null 2>&1; sleep 4; check "opened again"; [ "$(pgrep -f 'MacOS/handy$')" = "$P" ] || { echo "FAIL not the same process"; FAIL=1; }
open /Applications/Vozerio.app; sleep 4; check "opened from Finder"
kill -9 $(pgrep -f 'MacOS/handy$'); sleep 1; $N >/dev/null 2>&1 & $N >/dev/null 2>&1 & $N >/dev/null 2>&1 & sleep 30; check "three started at once"
quit $(pgrep -f 'MacOS/handy$'); sleep 7; echo "after quitting: $(count)"
exit $FAIL
