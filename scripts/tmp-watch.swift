// Prints each change of the activation policy of com.pais.handy for N seconds.
import AppKit
setvbuf(stdout, nil, _IONBF, 0)
var last: [pid_t: Int] = [:]; let t0 = Date(), limit = Double(CommandLine.arguments[1])!
while Date().timeIntervalSince(t0) < limit {
  RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.001))
  for a in NSRunningApplication.runningApplications(withBundleIdentifier: "com.pais.handy") {
    let p = a.activationPolicy.rawValue
    if last[a.processIdentifier] != p { last[a.processIdentifier] = p; print(String(format: "POLICY %.3f pid=%d %@", Date().timeIntervalSince(t0), a.processIdentifier, ["regular", "accessory", "prohibited"].indices.contains(p) ? ["regular", "accessory", "prohibited"][p] : "gone")) }
  }
}
