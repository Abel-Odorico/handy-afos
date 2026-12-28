import ScreenCaptureKit
import AppKit
class Out: NSObject, SCStreamOutput { var n = 0; var last: CVPixelBuffer?
  func stream(_ s: SCStream, didOutputSampleBuffer b: CMSampleBuffer, of t: SCStreamOutputType) { if let p = b.imageBuffer { n += 1; last = p } } }
func count(_ img: CGImage) -> String {
  let c = CGContext(data: nil, width: img.width, height: img.height, bitsPerComponent: 8, bytesPerRow: img.width*4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
  c.draw(img, in: CGRect(x: 0, y: 0, width: img.width, height: img.height))
  let p = c.data!.bindMemory(to: UInt8.self, capacity: img.width*img.height*4); var r = 0, g = 0
  for i in 0..<(img.width*img.height) { let a = p[i*4], b = p[i*4+1], d = p[i*4+2]; if a > 200 && b < 80 && d < 80 { r += 1 }; if b > 200 && a < 130 && d < 130 { g += 1 } }
  return "red=\(r) green=\(g) of \(img.width)x\(img.height)"
}
@main struct M { static func main() async {
  do {
    let c = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
    let f = SCContentFilter(display: c.displays[0], excludingWindows: [])
    let k = SCStreamConfiguration(); k.width = c.displays[0].width; k.height = c.displays[0].height
    print("SCK screenshot", count(try await SCScreenshotManager.captureImage(contentFilter: f, configuration: k)))
    let o = Out(); let s = SCStream(filter: f, configuration: k, delegate: nil)
    try s.addStreamOutput(o, type: .screen, sampleHandlerQueue: DispatchQueue(label: "q"))
    print("SCK stream start", Date().timeIntervalSince1970); try await s.startCapture()
    try await Task.sleep(nanoseconds: 5_000_000_000)
    if let p = o.last { let ci = CIImage(cvPixelBuffer: p); print("SCK stream frames", o.n, count(CIContext().createCGImage(ci, from: ci.extent)!)) } else { print("SCK stream no frames") }
    try await s.stopCapture(); print("SCK stream stop", Date().timeIntervalSince1970)
  } catch { print("SCK error", error) }
} }
