import AppKit
let pid = pid_t(CommandLine.arguments[1])!, want = CommandLine.arguments[2]
let app = AXUIElementCreateApplication(pid)
func get(_ e: AXUIElement, _ a: String) -> AnyObject? { var v: AnyObject?; AXUIElementCopyAttributeValue(e, a as CFString, &v); return v }
var seen: [String] = []
func walk(_ e: AXUIElement, _ d: Int) -> Bool {
  let role = get(e, "AXRole") as? String ?? "", t = (get(e, "AXTitle") as? String ?? "") + (get(e, "AXDescription") as? String ?? "")
  if role == "AXButton" { seen.append(t); if t.contains(want) { print("press", t, AXUIElementPerformAction(e, "AXPress" as CFString).rawValue); return true } }
  if d > 60 { return false }
  for c in (get(e, "AXChildren") as? [AXUIElement]) ?? [] { if walk(c, d + 1) { return true } }
  return false
}
print("trusted", AXIsProcessTrusted())
for i in 0..<25 { seen = []; if walk(app, 0) { exit(0) }; sleep(1) }
print("not found; buttons:", seen); exit(1)
