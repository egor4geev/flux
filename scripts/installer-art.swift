import AppKit
// The installers' pictures, drawn from the logo: islands on glass, as in Flux itself.
//
//   swift scripts/installer-art.swift
//     scripts/dmg/background.tiff            the disk image's window, 1x and 2x in one file
//     scripts/dmg/volume.icns                the icon of the mounted disk
//     scripts/windows/wizard/poster-*.png    the welcome and the last page of Setup
//     scripts/windows/wizard/logo-*.png      the corner of its other pages
//
// Committed: CI doesn't draw them. Run again after the logo changes; needs macOS (swift, tiffutil,
// iconutil). One picture serves every version and language, so no words but the name are in them.
let root = URL(fileURLWithPath: CommandLine.arguments[0]).standardizedFileURL
    .deletingLastPathComponent().deletingLastPathComponent()
let logo = NSImage(contentsOf: root.appendingPathComponent("flux-app/assets/brand/logo.svg"))!
// "Flux" in Inter Display SemiBold as outlines, 1000 units to the em: no font is needed here.
let wordmark = """
M61 0L189 0L189 -308L524 -308L524 -417L189 -417L189 -616L550 -616L550 -728L61 -728ZM735 -728L612 -728L612 0L735 0Z\
M1013 10C1084 10 1137 -21 1172 -79L1172 0L1293 0L1293 -516L1169 -516L1169 -224C1169 -136 1121 -98 1056 -98\
C991 -98 952 -137 952 -213L952 -516L829 -516L829 -193C829 -61 905 10 1013 10Z\
M1341 0L1478 0L1541 -92C1560 -122 1579 -151 1597 -179C1615 -151 1632 -122 1651 -92L1713 0L1851 0L1666 -265\
L1842 -516L1707 -516L1652 -434C1633 -403 1616 -375 1598 -346C1580 -375 1563 -403 1544 -434L1491 -516L1353 -516L1528 -263Z
"""
let srgb = CGColorSpace(name: CGColorSpace.sRGB)!

func color(_ hex: Int, _ alpha: CGFloat = 1) -> CGColor {
    let part = { (shift: Int) in CGFloat(hex >> shift & 255) / 255 }
    return CGColor(colorSpace: srgb, components: [part(16), part(8), part(0), alpha])!
}

/// A picture of `size` points in `width` × `height` pixels, drawn with y going down, as on the web.
func picture(_ size: CGSize, _ width: Int, _ height: Int, opaque: Bool = false, draw: (CGContext) -> Void) -> NSBitmapImageRep {
    let alpha: CGImageAlphaInfo = opaque ? .noneSkipLast : .premultipliedLast
    let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
                            space: srgb, bitmapInfo: alpha.rawValue)!
    context.translateBy(x: 0, y: CGFloat(height))
    context.scaleBy(x: CGFloat(width) / size.width, y: -CGFloat(height) / size.height)
    NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: true)
    draw(context)
    let rep = NSBitmapImageRep(cgImage: context.makeImage()!)
    rep.size = size
    return rep
}

extension CGContext {
    /// Runs `draw` and takes back what it set: a clip, a shadow, a transform.
    func apart(_ draw: () -> Void) {
        saveGState()
        draw()
        restoreGState()
    }

    /// A linear gradient over `area` at `angle` degrees, as in CSS: 180 goes from top to bottom.
    func linear(_ area: CGRect, _ angle: CGFloat, _ stops: [(CGFloat, CGColor)]) {
        let gradient = CGGradient(colorsSpace: srgb, colors: stops.map(\.1) as CFArray, locations: stops.map(\.0))!
        let turn = angle * .pi / 180
        let half = (abs(area.width * sin(turn)) + abs(area.height * cos(turn))) / 2
        let (dx, dy) = (sin(turn) * half, -cos(turn) * half)
        drawLinearGradient(gradient, start: CGPoint(x: area.midX - dx, y: area.midY - dy),
                           end: CGPoint(x: area.midX + dx, y: area.midY + dy),
                           options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
    }

    /// A glow of `hex` that fades out at the edge of an ellipse.
    func glow(_ center: CGPoint, _ radii: CGSize, _ hex: Int, _ alpha: CGFloat) {
        apart {
            translateBy(x: center.x, y: center.y)
            scaleBy(x: radii.width, y: radii.height)
            let gradient = CGGradient(colorsSpace: srgb, colors: [color(hex, alpha), color(hex, 0)] as CFArray,
                                      locations: [0, 1])!
            drawRadialGradient(gradient, startCenter: .zero, startRadius: 0, endCenter: .zero, endRadius: 1, options: [])
        }
    }

    func rounded(_ area: CGRect, _ radius: CGFloat) -> CGPath {
        CGPath(roundedRect: area, cornerWidth: radius, cornerHeight: radius, transform: nil)
    }

    /// A shadow of `area` alone, not under it: the glass above lets the background through.
    func shadow(around area: CGRect, _ radius: CGFloat, dy: CGFloat, blur: CGFloat, _ shade: CGColor) {
        apart {
            let far = CGPath(rect: area.insetBy(dx: -400, dy: -400), transform: nil)
            addPath(far)
            addPath(rounded(area, radius))
            clip(using: .evenOdd)
            // Shadows don't follow the transform: y goes up in them, and lengths are pixels.
            let scale = abs(ctm.a)
            setShadow(offset: CGSize(width: 0, height: -dy * scale), blur: blur * scale, color: shade)
            setFillColor(color(0))
            addPath(rounded(area, radius))
            fillPath()
        }
    }

    /// An island of glass: a tint from top to bottom, an edge, a bright line under the upper edge.
    func glass(_ area: CGRect, _ radius: CGFloat, tint: [(CGFloat, CGColor)], edge: CGFloat, light: CGFloat) {
        apart {
            addPath(rounded(area, radius))
            clip()
            linear(area, 180, tint)
        }
        apart {
            addPath(rounded(area.insetBy(dx: 0.5, dy: 0.5), radius - 0.5))
            setStrokeColor(color(0xffffff, edge))
            setLineWidth(1)
            strokePath()
        }
        apart {
            clip(to: CGRect(x: area.minX, y: area.minY, width: area.width, height: radius))
            addPath(rounded(area.insetBy(dx: 1.5, dy: 1.5), radius - 1.5))
            replacePathWithStrokedPath()
            clip()
            linear(CGRect(x: area.minX, y: area.minY, width: area.width, height: radius), 180,
                   [(0, color(0xffffff, light)), (1, color(0xffffff, 0))])
        }
    }

    /// The logo's tile: `area` is the tile itself, 94 of the 100 units of its file.
    func tile(_ area: CGRect) {
        let margin = area.width * 3 / 94
        logo.draw(in: area.insetBy(dx: -margin, dy: -margin), from: .zero, operation: .sourceOver, fraction: 1,
                  respectFlipped: true, hints: nil)
    }

    /// The name, `size` points to the em, with the middle of its capitals at `y`.
    func name(centerX: CGFloat, y: CGFloat, size: CGFloat, _ hex: Int) {
        let svg = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 -800 1912 900' width='1912' height='900'>"
            + "<path d='\(wordmark)' fill='#\(String(format: "%06x", hex))'/></svg>"
        let unit = size / 1000
        NSImage(data: Data(svg.utf8))!.draw(
            in: CGRect(x: centerX - 956 * unit, y: y + (364 - 800) * unit, width: 1912 * unit, height: 900 * unit),
            from: .zero, operation: .sourceOver, fraction: 1, respectFlipped: true, hints: nil)
    }
}

func write(_ rep: NSBitmapImageRep, _ path: URL) {
    try! rep.representation(using: .png, properties: [:])!.write(to: path)
}

func run(_ tool: String, _ arguments: [String]) {
    let process = Process()
    process.executableURL = URL(fileURLWithPath: tool)
    process.arguments = arguments
    process.standardOutput = FileHandle.nullDevice
    try! process.run()
    process.waitUntilExit()
    if process.terminationStatus != 0 { fail("\(tool) failed") }
}

func fail(_ words: String) -> Never {
    fflush(stdout)
    FileHandle.standardError.write("error: \(words)\n".data(using: .utf8)!)
    exit(1)
}

// The disk image's window. The design is 660 × 400, the window of scripts/dmg/layout.py; the picture
// goes on to the right and below, for a system whose title bar leaves more of the window.
let window = CGSize(width: 660, height: 400), canvas = CGSize(width: 690, height: 500)

func diskWindow(_ context: CGContext) {
    // Dark at the top; under the icons a middle tone. Finder writes their names in black on a picture,
    // in the dark theme too (macOS 15 to 27); white is read there as well, should a version choose it.
    context.linear(CGRect(origin: .zero, size: window), 180, [
        (0, color(0x14233c)), (0.3, color(0x243c60)), (0.62, color(0x627ca3)), (0.7, color(0x627ca3)), (1, color(0x4a6187)),
    ])
    let wide = window.width, high = window.height
    context.glow(CGPoint(x: wide / 2, y: high * -0.08), CGSize(width: wide * 0.52, height: high * 0.42), 0x6ac1f6, 0.42)
    context.glow(CGPoint(x: wide * 0.24, y: 156), CGSize(width: 250, height: 104), 0x569fff, 0.22)
    context.glow(CGPoint(x: wide * 0.76, y: 156), CGSize(width: 250, height: 104), 0x78b8f0, 0.2)

    let island = CGRect(x: 34, y: 86, width: 592, height: 264)
    context.shadow(around: island, 18, dy: 16, blur: 38, color(0x080e1a, 0.34))
    context.glass(island, 18, tint: [(0, color(0xffffff, 0.12)), (0.54, color(0xffffff, 0.07)), (1, color(0xffffff, 0.11))],
                  edge: 0.2, light: 0.42)
    context.name(centerX: wide / 2, y: 44, size: 27, 0xf3f7ff)

    let pill = CGRect(x: 330 - 34, y: 190 - 18, width: 68, height: 36)
    context.glass(pill, 18, tint: [(0, color(0x0f1828, 0.3)), (1, color(0x0f1828, 0.3))], edge: 0.24, light: 0.3)
    context.apart {
        context.setLineWidth(2.1)
        context.setLineCap(.round)
        context.setLineJoin(.round)
        for (step, alpha) in [(-1, 0.42), (0, 0.72), (1, 1.0)] {
            let x = 330 + CGFloat(step) * 13
            context.setStrokeColor(color(0xffffff, alpha))
            context.move(to: CGPoint(x: x - 2.6, y: 184.5))
            context.addLine(to: CGPoint(x: x + 2.9, y: 190))
            context.addLine(to: CGPoint(x: x - 2.6, y: 195.5))
            context.strokePath()
        }
    }
}

/// The contrast of a name in black and in white under the icon at `x`: the worst pixel of its place.
func contrast(_ rep: NSBitmapImageRep, under x: CGFloat) -> (black: CGFloat, white: CGFloat) {
    let linear = { (part: CGFloat) in part <= 0.04045 ? part / 12.92 : pow((part + 0.055) / 1.055, 2.4) }
    let scale = CGFloat(rep.pixelsWide) / canvas.width
    var (darkest, brightest): (CGFloat, CGFloat) = (1, 0)
    for y in stride(from: 256 * scale, to: 278 * scale, by: 1) {
        for x in stride(from: (x - 60) * scale, to: (x + 60) * scale, by: 1) {
            let pixel = rep.colorAt(x: Int(x), y: Int(y))!
            let light = 0.2126 * linear(pixel.redComponent) + 0.7152 * linear(pixel.greenComponent) + 0.0722 * linear(pixel.blueComponent)
            (darkest, brightest) = (min(darkest, light), max(brightest, light))
        }
    }
    return ((darkest + 0.05) / 0.05, 1.05 / (brightest + 0.05))
}

// The mounted disk: a small drive with the logo on its lid, seen from slightly above. The smallest
// sizes keep only what is still seen in them.
func drive(_ context: CGContext, small: Bool) {
    let lid = CGRect(x: 76, y: 176, width: 872, height: 596), radius: CGFloat = 140
    let body = lid.offsetBy(dx: 0, dy: 84)
    context.shadow(around: body, radius, dy: 20, blur: 44, color(0x0a1220, 0.45))
    context.apart {
        context.addPath(context.rounded(body, radius))
        context.clip()
        context.linear(body, 180, [(0.7, color(0x8191a8)), (1, color(0x4d5b70))])
    }
    context.apart {
        context.addPath(context.rounded(lid, radius))
        context.clip()
        context.linear(lid, 165, [(0, color(0xfafcff)), (0.5, color(0xdce4ee)), (1, color(0xb3c0d1))])
    }
    context.apart {
        context.addPath(context.rounded(lid.insetBy(dx: 3, dy: 3), radius - 3))
        context.setStrokeColor(color(0xffffff, 0.85))
        context.setLineWidth(6)
        context.strokePath()
    }
    let side: CGFloat = small ? 470 : 392
    let tile = CGRect(x: lid.midX - side / 2, y: lid.midY - side / 2, width: side, height: side)
    context.shadow(around: tile, side * 0.23, dy: 10, blur: 24, color(0x0a1a34, 0.4))
    context.tile(tile)
    guard !small else { return }
    let light = CGPoint(x: lid.maxX - 176, y: 814)
    context.glow(light, CGSize(width: 40, height: 40), 0x6ac1f6, 0.7)
    context.setFillColor(color(0xc4eaff))
    context.fillEllipse(in: CGRect(x: light.x - 11, y: light.y - 11, width: 22, height: 22))
}

// The first and the last page of Setup: the logo above, the name below, waves behind them.
let tall = CGSize(width: 164, height: 314)

func poster(_ context: CGContext) {
    context.linear(CGRect(origin: .zero, size: tall), 165, [(0, color(0x173463)), (0.52, color(0x10203d)), (1, color(0x0a1324))])
    context.glow(CGPoint(x: 33, y: 47), CGSize(width: 175, height: 175), 0x6ac1f6, 0.42)
    context.glow(CGPoint(x: 139, y: 276), CGSize(width: 160, height: 160), 0x569fff, 0.3)
    for (hex, start, bend, end) in [(0x6ac1f6, 226.0, 184.0, 212.0), (0x3479ce, 259.0, 222.0, 254.0)] {
        context.move(to: CGPoint(x: 0, y: start))
        context.addQuadCurve(to: CGPoint(x: tall.width, y: end), control: CGPoint(x: 66, y: bend))
        context.addLine(to: CGPoint(x: tall.width, y: tall.height))
        context.addLine(to: CGPoint(x: 0, y: tall.height))
        context.closePath()
        context.setFillColor(color(hex, 0.2))
        context.fillPath()
    }
    let tile = CGRect(x: 18, y: 22, width: 54, height: 54)
    context.shadow(around: tile, 12.5, dy: 6, blur: 16, color(0, 0.42))
    context.tile(tile)
    context.name(centerX: 45, y: 283, size: 27, 0xf4f8ff)
}

let work = URL(fileURLWithPath: NSTemporaryDirectory()).appendingPathComponent("flux-installer-art-\(getpid())")
let iconset = work.appendingPathComponent("volume.iconset"), wizard = root.appendingPathComponent("scripts/windows/wizard")
for folder in [iconset, wizard] {
    try! FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
}

let once = work.appendingPathComponent("background.png"), twice = work.appendingPathComponent("background@2x.png")
write(picture(canvas, 690, 500, opaque: true, draw: diskWindow), once)
let retina = picture(canvas, 1380, 1000, opaque: true, draw: diskWindow)
write(retina, twice)
run("/usr/bin/tiffutil", ["-cathidpicheck", once.path, twice.path, "-out",
                          root.appendingPathComponent("scripts/dmg/background.tiff").path])
for (file, x) in [("Flux.app", 172.0), ("Applications", 488.0)] {
    let (black, white) = contrast(retina, under: x)
    print(String(format: "%@: its name's contrast is %.2f in black, %.2f in white", file, black, white))
    if black < 5.5 || white < 3.5 { fail("that is too low to read: 5.5 in black and 3.5 in white at least") }
}

for size in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let pixels = size * scale
        write(picture(CGSize(width: 1024, height: 1024), pixels, pixels) { drive($0, small: pixels <= 32) },
              iconset.appendingPathComponent("icon_\(size)x\(size)\(scale == 2 ? "@2x" : "").png"))
    }
}
run("/usr/bin/iconutil", ["-c", "icns", iconset.path, "-o", root.appendingPathComponent("scripts/dmg/volume.icns").path])

// The places of the pictures in Setup's window at each scale of the screen, in pixels (Inno Setup
// 6.6 and newer): the system font's size decides, so they aren't multiples of the first.
for (percent, width, height, side) in [
    (100, 202, 386, 58), (125, 269, 515, 77), (150, 336, 643, 97), (175, 403, 772, 116),
    (200, 430, 824, 124), (250, 534, 1022, 159),
] {
    write(picture(tall, width, height, opaque: true, draw: poster), wizard.appendingPathComponent("poster-\(percent).png"))
    write(picture(CGSize(width: 100, height: 100), side, side) { $0.tile(CGRect(x: 5, y: 5, width: 90, height: 90)) },
          wizard.appendingPathComponent("logo-\(percent).png"))
}
try! FileManager.default.removeItem(at: work)
