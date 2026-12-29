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
check() { sleep 1; look "$1"; [ "$(count)" = 1 ] && [ ! -d /Applications/Handy.app ] && [ -d /Applications/Vozerio.app ] && echo "PASS $1" || { echo "FAIL $1"; FAIL=1; }; grep -a "Older copies\|Renamed\|Trying the name\|Keeping the name\|login item\|System languages\|secure-input mon" $LOG | tail -9; }
update() { quit $1; sleep 1; rm -rf /Applications/Handy.app; cp -R $NEW /Applications/Handy.app; $H >/dev/null 2>&1 & }
cat > dock.swift <<'S'
import AppKit
func get(_ e: AXUIElement, _ a: String) -> AnyObject? { var v: AnyObject?; AXUIElementCopyAttributeValue(e, a as CFString, &v); return v }
print("DOCKAX", AXIsProcessTrusted(), (get(AXUIElementCreateApplication(NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.dock")[0].processIdentifier), "AXChildren") as? [AXUIElement] ?? []).count)
let d = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.dock")[0]
for l in get(AXUIElementCreateApplication(d.processIdentifier), "AXChildren") as? [AXUIElement] ?? [] { for i in get(l, "AXChildren") as? [AXUIElement] ?? [] { let t = get(i, "AXTitle") as? String ?? ""; if t.contains("andy") || t.contains("ozerio") { print("DOCK", t, get(i, "AXURL") ?? "", get(i, "AXIsApplicationRunning") ?? "") } } }
S
swiftc -suppress-warnings -o dock dock.swift
old; defaults write com.apple.dock persistent-apps -array "<dict><key>tile-data</key><dict><key>file-data</key><dict><key>_CFURLString</key><string>file:///Applications/Handy.app/</string><key>_CFURLStringType</key><integer>15</integer></dict></dict></dict>"; killall Dock; sleep 5; ./dock
three; ./dock; update $(pgrep -f 'MacOS/handy$' | tail -1); sleep 18; sample $(pgrep -f "MacOS/handy$") 1 -file m.txt >/dev/null 2>&1; echo MAIN; sed -n 20,75p m.txt; sleep 35; check "update from three healthy copies"; ./dock; sudo sfltool dumpbtm | grep -iE -B3 -A12 "pais.handy" | head -60
three; P=$(pgrep -f 'MacOS/handy$'); set -- $P; kill -STOP $1 $2; update $3; sleep 60; check "update with two hung copies"
N=/Applications/Vozerio.app/Contents/MacOS/handy
kill -9 $(pgrep -f 'MacOS/handy$'); sleep 1; $N >/dev/null 2>&1 & $N >/dev/null 2>&1 & $N >/dev/null 2>&1 & sleep 30; check "three started at once"
quit $(pgrep -f 'MacOS/handy$'); sleep 7; echo "after quitting: $(count)"; P=$(pgrep -f 'MacOS/handy$') && { sample $P 1 -file s.txt; sed -n 20,60p s.txt; sleep 18; echo "after quitting, later: $(count)"; }
# Beside a Vozerio.app the name stays, and the app must still be found.
three; cp -R $NEW /Applications/Vozerio.app; update $(pgrep -f 'MacOS/handy$' | tail -1); sleep 28; look "no new name"
P=$(pgrep -f 'MacOS/handy$'); $H >/dev/null 2>&1; sleep 4; look "no new name, opened again"
[ "$(count)" = 1 ] && [ "$(pgrep -f 'MacOS/handy$')" = "$P" ] && [ ! -e "$D/fork-rename-failed" ] && echo "PASS no new name" || { echo "FAIL no new name"; FAIL=1; }
exit $FAIL
