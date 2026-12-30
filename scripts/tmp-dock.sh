A=x64; [ "$(uname -m)" = arm64 ] && A=aarch64
sw_vers; REPO=$PWD; cd "$RUNNER_TEMP"
tiles() { osascript -e 'tell application "System Events" to tell process "Dock" to get {name, value of attribute "AXIsApplicationRunning"} of UI elements of list 1' 2>&1; }
ls_() { lsappinfo list | grep -A9 -E "^ *[0-9]+\) \"($1)\"" | grep -E '^ *[0-9]+\)|pid =|coalition|exited' ; }
look() { echo "=== $1 $(date +%T)"; ps -axo pid,ppid,command | grep -E "MacOS/($2)" | grep -v grep; ls_ "$3"; echo "TILES $(tiles)"; }
echo "##### MINI"
mkdir -p Mini.app/Contents/MacOS; swiftc -o Mini.app/Contents/MacOS/mini $REPO/scripts/tmp-mini.swift
cat > Mini.app/Contents/Info.plist <<'P'
<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>test.mini</string><key>CFBundleName</key><string>Mini</string><key>CFBundleExecutable</key><string>mini</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>
P
cp -R Mini.app /Applications/; : > /tmp/mini.log
m() { pgrep -f 'MacOS/mini$' | tail -1; }
open /Applications/Mini.app; sleep 4; look "mini opened" mini Mini
for i in 1 2; do kill -USR1 $(m); sleep 5; look "mini spawn relaunch $i" mini Mini; done
kill -USR2 $(m); sleep 5; look "mini open -n relaunch" mini Mini
kill -USR2 $(m); sleep 5; look "mini open -n relaunch again" mini Mini
cat /tmp/mini.log; pkill -9 mini
echo "##### REAL"
swiftc -o press $REPO/scripts/press.swift
curl -fsSL -o old.tgz https://github.com/Abel-Odorico/handy-afos/releases/download/abel-v0.10.3021/Vozerio_$A.app.tar.gz && mkdir o && tar xzf old.tgz -C o
D="$HOME/Library/Application Support/com.pais.handy"; mkdir -p "$D/models"
main() { pgrep -f 'MacOS/handy$' | head -1; }
cp -R o/Vozerio.app /Applications/Vozerio.app; open /Applications/Vozerio.app; sleep 14
kill $(main); sleep 3
python3 - "$D/settings_store.json" <<'P'
import json,sys
p=sys.argv[1]; d=json.load(open(p)); d["settings"].update(onboarding_completed=True, update_checks_enabled=True, app_language="en")
json.dump(d,open(p,"w"))
P
open /Applications/Vozerio.app; sleep 14; look "real before" handy Vozerio
P=$(main); ./press $P "Update and restart"
for i in $(seq 1 40); do sleep 2; [ "$(main)" != "$P" ] && break; done; sleep 15
look "real updated" handy Vozerio
defaults read /Applications/Vozerio.app/Contents/Info.plist CFBundleShortVersionString
screencapture -x c.png && sips -s format jpeg -s formatOptions 40 -Z 1200 c.png --out c.jpg >/dev/null; echo SHOT; base64 -i c.jpg | fold -w 200; echo ENDSHOT
