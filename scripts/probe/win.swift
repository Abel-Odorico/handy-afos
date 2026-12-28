import AppKit
// Red = sharingType none, green = normal. Prints every sign of capture.
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
func box(_ x: CGFloat, _ c: NSColor, _ s: NSWindow.SharingType) -> NSPanel {
  let w = NSPanel(contentRect: NSRect(x: x, y: 200, width: 200, height: 200), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
  w.backgroundColor = c; w.level = .statusBar; w.sharingType = s; w.isReleasedWhenClosed = false
  w.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
  w.orderFrontRegardless(); return w
}
let red = box(100, NSColor(srgbRed: 1, green: 0, blue: 0, alpha: 1), .none)
let green = box(400, NSColor(srgbRed: 0, green: 1, blue: 0, alpha: 1), .readOnly)
let sky = dlopen("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight", RTLD_NOW)
let cg = dlopen("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics", RTLD_NOW)
func sym(_ n: String) -> UnsafeMutableRawPointer? { dlsym(cg, n) ?? dlsym(sky, n) }
typealias B = @convention(c) () -> Bool
let watcher = sym("CGSIsScreenWatcherPresent") ?? sym("SLSIsScreenWatcherPresent")
print("symbol watcher", watcher != nil, "notify", sym("CGSRegisterNotifyProc") != nil)
typealias CB = @convention(c) (UInt32, UnsafeMutableRawPointer?, UInt32, UnsafeMutableRawPointer?) -> Void
typealias Reg = @convention(c) (CB, UInt32, UnsafeMutableRawPointer?) -> Int32
let cb: CB = { e, _, _, _ in print("NOTIFY", e, Date().timeIntervalSince1970); fflush(stdout) }
if let r = sym("CGSRegisterNotifyProc") {
  let f = unsafeBitCast(r, to: Reg.self)
  for e: UInt32 in [1502, 1503] { print("register", e, f(cb, e, nil)) }
}
var last = ""
Timer.scheduledTimer(withTimeInterval: 0.25, repeats: true) { _ in
  let w = watcher.map { unsafeBitCast($0, to: B.self)() }
  let s = "watcher=\(String(describing: w)) red.active=\(red.hasActiveWindowSharingSession) green.active=\(green.hasActiveWindowSharingSession)"
  if s != last { last = s; print("STATE", Date().timeIntervalSince1970, s); fflush(stdout) }
}
app.run()
