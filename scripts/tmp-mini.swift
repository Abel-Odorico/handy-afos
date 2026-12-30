import AppKit
import WebKit
let exe = Bundle.main.executablePath!, bundle = Bundle.main.bundlePath
var keep: [Any] = []
func on(_ s: Int32, _ f: @escaping () -> Void) { signal(s, SIG_IGN); let d = DispatchSource.makeSignalSource(signal: s, queue: .main); d.setEventHandler(handler: f); d.resume(); keep.append(d) }
let app = NSApplication.shared
app.setActivationPolicy(.regular)
print("start", getpid(), "launchDate", NSRunningApplication.current.launchDate as Any)
// spawn = what tauri's restart does; open = LaunchServices
on(SIGUSR1) { let p = Process(); p.executableURL = URL(fileURLWithPath: exe); try! p.run(); exit(0) }
on(SIGUSR2) { let p = Process(); p.executableURL = URL(fileURLWithPath: "/usr/bin/open"); p.arguments = ["-n", bundle]; try! p.run(); p.waitUntilExit(); exit(0) }
let w = NSWindow(contentRect: NSRect(x: 100, y: 100, width: 200, height: 100), styleMask: [.titled], backing: .buffered, defer: false)
let web = WKWebView(frame: NSRect(x: 0, y: 0, width: 200, height: 100)); web.loadHTMLString("<h1>hi</h1>", baseURL: nil); w.contentView = web
w.makeKeyAndOrderFront(nil)
DispatchQueue.main.asyncAfter(deadline: .now() + 1) {
  let s = "\(getpid()) launchDate=\(String(describing: NSRunningApplication.current.launchDate)) ppid=\(getppid())\n"
  let h = FileHandle(forWritingAtPath: "/tmp/mini.log")!; h.seekToEndOfFile(); h.write(s.data(using: .utf8)!)
}
app.run()
