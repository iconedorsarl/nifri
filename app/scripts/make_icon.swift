#!/usr/bin/env swift
// Generate Nifri's macOS AppIcon.icns from the brand mark (assets/brand/).
// Usage: swift app/scripts/make_icon.swift [output.icns]
import AppKit
import CoreGraphics
import Foundation

let outPath = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "app/Resources/AppIcon.icns"

func color(_ hex: UInt32, alpha: CGFloat = 1.0) -> CGColor {
    CGColor(
        colorSpace: CGColorSpace(name: CGColorSpace.sRGB)!,
        components: [
            CGFloat((hex >> 16) & 0xFF) / 255.0,
            CGFloat((hex >> 8) & 0xFF) / 255.0,
            CGFloat(hex & 0xFF) / 255.0,
            alpha,
        ]
    )!
}

func drawIcon(size px: Int) -> NSBitmapImageRep {
    let s = CGFloat(px)
    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: px,
        pixelsHigh: px,
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .deviceRGB,
        bytesPerRow: 0,
        bitsPerPixel: 0
    )!
    rep.size = NSSize(width: s, height: s)

    NSGraphicsContext.saveGraphicsState()
    let ctx = NSGraphicsContext(bitmapImageRep: rep)!.cgContext

    // Flip to top-left origin so the mark's coordinates (assets/brand/) match directly.
    ctx.translateBy(x: 0, y: s)
    ctx.scaleBy(x: 1, y: -1)

    // Standard macOS Big Sur+ icon inset (~9.7% margin), brand indigo tile.
    let inset = s * (100.0 / 1024.0)
    let box = CGRect(x: inset, y: inset, width: s - 2 * inset, height: s - 2 * inset)
    let radius = box.width * 0.225
    ctx.addPath(CGPath(roundedRect: box, cornerWidth: radius, cornerHeight: radius, transform: nil))
    ctx.setFillColor(color(0x3D35E0))
    ctx.fillPath()

    // The Nifri mark, drawn in its 256 grid (assets/brand/nifri-symbol.svg):
    // a tile 24...232 whose top-left corner is sharp (the pointer tip), the
    // other corners radius 72, and three voice bars cut out of it.
    let k = box.width / 256.0 * 0.625
    let o = CGPoint(x: box.midX - 128 * k, y: box.midY - 128 * k)
    func pt(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: o.x + x * k, y: o.y + y * k) }
    let tile = CGMutablePath()
    tile.move(to: pt(24, 24))
    tile.addLine(to: pt(160, 24))
    tile.addArc(center: pt(160, 96), radius: 72 * k, startAngle: -.pi / 2, endAngle: 0, clockwise: false)
    tile.addLine(to: pt(232, 160))
    tile.addArc(center: pt(160, 160), radius: 72 * k, startAngle: 0, endAngle: .pi / 2, clockwise: false)
    tile.addLine(to: pt(96, 232))
    tile.addArc(center: pt(96, 160), radius: 72 * k, startAngle: .pi / 2, endAngle: .pi, clockwise: false)
    tile.closeSubpath()
    ctx.addPath(tile)
    ctx.setFillColor(color(0xFFFFFF))
    ctx.fillPath()

    for (x, top, h) in [(99.0, 110.0, 64.0), (129.0, 90.0, 104.0), (159.0, 104.0, 76.0)] as [(CGFloat, CGFloat, CGFloat)] {
        let bar = CGRect(origin: pt(x, top), size: CGSize(width: 24 * k, height: h * k))
        ctx.addPath(CGPath(roundedRect: bar, cornerWidth: 12 * k, cornerHeight: 12 * k, transform: nil))
    }
    ctx.setFillColor(color(0x3D35E0))
    ctx.fillPath()

    NSGraphicsContext.restoreGraphicsState()
    return rep
}

let fm = FileManager.default
let tmpDir = URL(fileURLWithPath: NSTemporaryDirectory()).appendingPathComponent("Nifri-\(ProcessInfo.processInfo.processIdentifier).iconset")
try? fm.removeItem(at: tmpDir)
try fm.createDirectory(at: tmpDir, withIntermediateDirectories: true)

// iconset names: icon_<pt>x<pt>.png and the 2x variant with an "@2x" suffix.
let specs: [(String, Int)] = [16, 32, 128, 256, 512].flatMap { pt in
    [1, 2].map { scale in ("icon_\(pt)x\(pt)\(scale == 2 ? "@" + "2x" : "").png", pt * scale) }
}

for (name, px) in specs {
    let rep = drawIcon(size: px)
    let data = rep.representation(using: .png, properties: [:])!
    try data.write(to: tmpDir.appendingPathComponent(name))
}

let outURL = URL(fileURLWithPath: outPath)
try fm.createDirectory(at: outURL.deletingLastPathComponent(), withIntermediateDirectories: true)

let proc = Process()
proc.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
proc.arguments = ["-c", "icns", tmpDir.path, "-o", outURL.path]
try proc.run()
proc.waitUntilExit()
guard proc.terminationStatus == 0 else {
    fputs("iconutil failed with status \(proc.terminationStatus)\n", stderr)
    exit(1)
}

// Keep a 512px preview copy only if NIFRI_ICON_PREVIEW is set.
if let preview = ProcessInfo.processInfo.environment["NIFRI_ICON_PREVIEW"], !preview.isEmpty {
    try? fm.removeItem(atPath: preview)
    try fm.copyItem(at: tmpDir.appendingPathComponent("icon_512x512.png"), to: URL(fileURLWithPath: preview))
}

try? fm.removeItem(at: tmpDir)
print("wrote \(outURL.path)")
