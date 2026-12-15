// Draws the app icon: swift icon.swift <output.png>
import AppKit
let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 1024, pixelsHigh: 1024,
    bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
    colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
func bar(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ color: NSColor) {
    color.setFill()
    NSBezierPath(roundedRect: NSRect(x: x, y: y, width: w, height: 72), xRadius: 36, yRadius: 36).fill()
}
NSColor(white: 0.08, alpha: 1).setFill()
NSBezierPath(roundedRect: NSRect(x: 100, y: 100, width: 824, height: 824), xRadius: 185, yRadius: 185).fill()
let yellow = NSColor(red: 1, green: 0.84, blue: 0.31, alpha: 1)
bar(340, 676, 440, NSColor(white: 0.5, alpha: 1))
bar(340, 476, 440, .white)
bar(340, 276, 300, NSColor(white: 0.5, alpha: 1))
yellow.setFill()
let arrow = NSBezierPath()
arrow.move(to: NSPoint(x: 190, y: 582)); arrow.line(to: NSPoint(x: 290, y: 512))
arrow.line(to: NSPoint(x: 190, y: 442)); arrow.close(); arrow.fill()
try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: CommandLine.arguments[1]))
