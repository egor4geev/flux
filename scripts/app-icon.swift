import AppKit
// App icon: the color tile of flux-app/assets/brand/logo.svg on the macOS icon grid (body 824 of
// 1024) with a shadow under it. Writes an .iconset for `iconutil -c icns`.
//   swift scripts/app-icon.swift flux-app/assets/brand/logo.svg target/release/flux.iconset
let args = CommandLine.arguments
guard args.count == 3, let logo = NSImage(contentsOfFile: args[1]) else {
    FileHandle.standardError.write("usage: app-icon.swift <logo.svg> <out.iconset>\n".data(using: .utf8)!)
    exit(2)
}
let out = URL(fileURLWithPath: args[2])
try? FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)

func render(_ px: Int) -> Data {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: px, pixelsHigh: px, bitsPerSample: 8,
                               samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                               colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    let s = CGFloat(px) / 1024
    let body = NSRect(x: 100 * s, y: 100 * s, width: 824 * s, height: 824 * s)
    // Shadow under the tile, as on system icons; its fill is hidden by the tile.
    NSGraphicsContext.saveGraphicsState()
    let shadow = NSShadow()
    shadow.shadowColor = NSColor(white: 0, alpha: 0.35)
    shadow.shadowOffset = NSSize(width: 0, height: -12 * s)
    shadow.shadowBlurRadius = 28 * s
    shadow.set()
    NSColor(srgbRed: 0.07, green: 0.22, blue: 0.46, alpha: 1).setFill()
    // Slightly inside the tile: its dark fill must not show through the antialiased edge.
    let inner = body.insetBy(dx: 4 * s, dy: 4 * s)
    NSBezierPath(roundedRect: inner, xRadius: 190 * s, yRadius: 190 * s).fill()
    NSGraphicsContext.restoreGraphicsState()
    // The tile takes 94 of the picture's 100 units: the picture is that much larger than the body.
    let side = body.width * 100 / 94
    logo.draw(in: NSRect(x: body.midX - side / 2, y: body.midY - side / 2, width: side, height: side))
    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])!
}

for base in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let name = scale == 1 ? "icon_\(base)x\(base).png" : "icon_\(base)x\(base)@2x.png"
        try! render(base * scale).write(to: out.appendingPathComponent(name))
    }
}
