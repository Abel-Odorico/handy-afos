set -x; A=x64; [ "$(uname -m)" = arm64 ] && A=aarch64
sw_vers
cd "$RUNNER_TEMP"
base=https://github.com/Abel-Odorico/handy-afos/releases/download
get() { mkdir -p $1; curl -fsSL -o $1.tgz $base/abel-v$1/Vozerio_$A.app.tar.gz && tar xzf $1.tgz -C $1; ls $1; }
get 0.10.3019; get 0.10.3020
rm -rf /Applications/Handy.app; cp -R 0.10.3019/*.app /Applications/Handy.app
xattr -dr com.apple.quarantine /Applications/Handy.app
plutil -p /Applications/Handy.app/Contents/Info.plist
look() { set +x; echo "=== $1"; pgrep -lf 'Contents/MacOS/handy' ; lsappinfo list | grep -iA6 -E '"(vozerio|handy)"' ; echo "--- dock"; lsappinfo visibleProcessList; set -x; }
BIN=/Applications/Handy.app/Contents/MacOS/handy
open -g /Applications/Handy.app & sleep 20; look "app opened"
tail -30 ~/Library/Logs/com.pais.handy/handy.log
# workers by hand, stdin held open
( sleep 100 | $BIN --transcribe-worker >/dev/null 2>w.log ) &
sleep 15; look "plus a transcription worker"
curl -fsSL -o voice.gguf https://huggingface.co/handy-computer/diar_streaming_sortformer_4spk-v2.1-gguf/resolve/main/diar_streaming_sortformer_4spk-v2.1-Q8_0.gguf
( sleep 80 | $BIN --fork-voice-worker "$PWD/voice.gguf" > v.out 2>v.log ) &
sleep 25; look "plus a voice worker"; cat v.out; tail -5 v.log
# a launch by path, a copy with another name
$BIN & sleep 8; look "second launch by path"
cp -R 0.10.3020/*.app /Applications/Vozerio.app
open /Applications/Vozerio.app & sleep 10; look "a second copy opened with open"
# as the updater does: move the bundle away, new one in place, then start it
mkdir old; mv /Applications/Handy.app old/current_app; cp -R 0.10.3020/*.app /Applications/Handy.app; rm -rf old
$BIN & sleep 8; look "started after replacing, old one still open"
rm -f /tmp/com_pais_handy_si.sock
$BIN & sleep 12; look "started with the socket gone"
open /Applications/Vozerio.app & sleep 10; look "open, socket gone"
for p in $(pgrep -f 'Contents/MacOS/handy$'); do osascript -l JavaScript -e "ObjC.import('AppKit'); \$.NSRunningApplication.runningApplicationWithProcessIdentifier($p).terminate" ; done
sleep 6; look "after asking all to quit"
ls ~/Library/Logs/DiagnosticReports | tail
