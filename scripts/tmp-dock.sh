A=x64; [ "$(uname -m)" = arm64 ] && A=aarch64
sw_vers
REPO=$PWD; cd "$RUNNER_TEMP"
swiftc -o press $REPO/scripts/press.swift
curl -fsSL -o old.tgz https://github.com/Abel-Odorico/handy-afos/releases/download/abel-v0.10.3018/Vozerio_$A.app.tar.gz && mkdir o && tar xzf old.tgz -C o
D="$HOME/Library/Application Support/com.pais.handy"; mkdir -p "$D/models"
curl -fsSL -o "$D/models/moonshine-tiny-Q8_0.gguf" https://huggingface.co/handy-computer/moonshine-tiny-gguf/resolve/main/moonshine-tiny-Q8_0.gguf
look() { echo "=== $1 $(date +%T)"; ps -axo pid,ppid,stat,etime,command | grep 'MacOS/handy' | grep -v grep; lsappinfo visibleProcessList; }
fresh() { pkill -9 -f MacOS/handy; sleep 1; rm -rf /Applications/Handy.app; cp -R o/Vozerio.app /Applications/Handy.app; open /Applications/Handy.app & sleep 14; }
main() { pgrep -f 'MacOS/handy$' | head -1; }
fresh; look first; grep -a -i "custom\|moonshine" ~/Library/Logs/com.pais.handy/handy.log | head -5
osascript -l JavaScript -e "ObjC.import('AppKit'); \$.NSRunningApplication.runningApplicationWithProcessIdentifier($(main)).terminate"; sleep 3
S="$D/settings_store.json"
SYS="/Library/Application Support/com.apple.TCC/TCC.db"; USR="$HOME/Library/Application Support/com.apple.TCC/TCC.db"
sudo sqlite3 "$SYS" "INSERT OR REPLACE INTO access(service,client,client_type,auth_value,auth_reason,auth_version,flags) VALUES('kTCCServiceAccessibility','com.pais.handy',0,2,4,1,0),('kTCCServiceListenEvent','com.pais.handy',0,2,4,1,0),('kTCCServicePostEvent','com.pais.handy',0,2,4,1,0);" && echo sysok
sqlite3 "$USR" "INSERT OR REPLACE INTO access(service,client,client_type,auth_value,auth_reason,auth_version,flags) VALUES('kTCCServiceMicrophone','com.pais.handy',0,2,2,1,0);" && echo userok
sudo pkill tccd; sleep 2
python3 - "$S" <<'P'
import json,sys
p=sys.argv[1]; d=json.load(open(p)); s=d["settings"]
s.update(onboarding_completed=True, selected_model="moonshine-tiny-Q8_0", spoken_languages=["en"], update_checks_enabled=True, app_language="en")
json.dump(d,open(p,"w")); print({k:v for k,v in s.items() if k in("selected_model","tray_icon_enabled","show_tray_icon","start_hidden")})
P
round() {
  fresh; P=$(main); look "round $1 before"
  [ "$2" = dictate ] && { /Applications/Handy.app/Contents/MacOS/handy --toggle-transcription; (say "hello this is a test of the dictation" || true) ; sleep 4; /Applications/Handy.app/Contents/MacOS/handy --toggle-transcription; sleep 8; look dictated; }
  ./press $P "Update and restart"
  for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25; do sleep 2; [ "$(pgrep -f 'MacOS/handy$' | wc -l)" -gt 1 ] && break; [ "$(main)" != "$P" ] && break; done
  look "switch"; sleep 10; look "10 s later"
  if kill -0 $P 2>/dev/null; then echo "OLD STILL ALIVE"; sample $P 1 -file s.txt >/dev/null 2>&1; sed -n 20,75p s.txt; fi
  ls -l /tmp/com_pais_handy_si.sock
  tail -n 12 ~/Library/Logs/com.pais.handy/handy.log
}
round 1 plain
round 2 dictate
screencapture -x c.png && sips -s format jpeg -s formatOptions 40 -Z 1000 c.png --out c.jpg >/dev/null; echo SHOT; base64 -i c.jpg | fold -w 200; echo ENDSHOT
round 3 dictate
