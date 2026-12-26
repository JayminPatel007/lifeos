import CoreText
import LifeOSDomain
import SwiftUI

/// An sRGB color that can be mixed exactly, as `docs/design.md` section 2 asks.
struct RGB: Equatable {
    let r, g, b: Double
    init(_ hex: UInt32) {
        (r, g, b) = (Double(hex >> 16 & 255), Double(hex >> 8 & 255), Double(hex & 255))
    }
    private init(r: Double, g: Double, b: Double) { (self.r, self.g, self.b) = (r, g, b) }
    /// `share` of this color in `base`.
    func mixed(_ share: Double, into base: RGB) -> RGB {
        RGB(
            r: r * share + base.r * (1 - share), g: g * share + base.g * (1 - share),
            b: b * share + base.b * (1 - share))
    }
    var color: Color { Color(.sRGB, red: r / 255, green: g / 255, blue: b / 255) }
}

/// The color tokens of `docs/design.md` section 2.
public struct Theme: Equatable, Sendable {
    public static let dark = Theme(isDark: true)
    public static let light = Theme(isDark: false)
    public let isDark: Bool

    private func pick(_ dark: UInt32, _ light: UInt32) -> Color { RGB(isDark ? dark : light).color }

    var bg: Color { pick(0x121317, 0xf7f7fa) }
    var panel: Color { panelRGB.color }
    var raised: Color { pick(0x262931, 0xe9eaf0) }
    var raisedHover: Color { pick(0x343842, 0xdadce6) }
    var line: Color { pick(0x282b34, 0xdfe1e9) }
    var text: Color { pick(0xf0f1f5, 0x15172a) }
    var text2: Color { pick(0xb7bac5, 0x4a4e61) }
    var text3: Color { pick(0x9296a3, 0x5d6175) }
    var accent: Color { pick(0xf0f1f5, 0x1b1d30) }
    var onAccent: Color { pick(0x15161b, 0xffffff) }
    var gone: Color { pick(0x30333d, 0xd9dbe4) }
    var attention: Color { pick(0xf3b14f, 0x8f4b00) }
    var error: Color { pick(0xff8379, 0xc0332a) }
    var done: Color { pick(0x70cfa0, 0x13734f) }
    var star: Color { pick(0xf5c451, 0x8f6300) }
    var accentHover: Color { pick(0xffffff, 0x34375a) }
    var notable: Color { pick(0xee86ac, 0xb83a6c) }
    var scrim: Color { isDark ? RGB(0x07080b).color.opacity(0.72) : RGB(0x15172a).color.opacity(0.45) }
    /// Text on a full hue.
    var onHue: Color { pick(0x15161b, 0xffffff) }
    /// Behind highlighted text.
    var highlight: Color { RGB(isDark ? 0xf5c451 : 0xffd84d).mixed(isDark ? 0.34 : 0.55, into: panelRGB).color }
    var offline: Color { pick(0x41292b, 0xecd0d0) }

    private var panelRGB: RGB { RGB(isDark ? 0x1b1d23 : 0xffffff) }

    private func rgb(_ hue: Hue?) -> RGB {
        let (dark, light): (UInt32, UInt32) =
            switch hue {
            case .coral: (0xff8268, 0xc4402a)
            case .indigo: (0x8c9dff, 0x4257d6)
            case .violet: (0xcf97ea, 0x9a4fb8)
            case .green: (0x4fcb9a, 0x127a52)
            case .cyan: (0x4fc3dc, 0x0e7490)
            case .lime: (0xa8c653, 0x5b7010)
            case .rose: (0xf288b9, 0xb0356f)
            case .tan: (0xc9a58a, 0x7d5a43)
            case nil: (0x777c8c, 0x80849a)
            }
        return RGB(isDark ? dark : light)
    }
    /// `nil` is the color of what serves no Goal.
    func hue(_ hue: Hue?) -> Color { rgb(hue).color }
    func card(_ hue: Hue) -> Color { rgb(hue).mixed(isDark ? 0.20 : 0.13, into: panelRGB).color }
    func chip(_ hue: Hue?) -> Color { rgb(hue).mixed(0.34, into: panelRGB).color }
    func edge(_ hue: Hue) -> Color { rgb(hue).mixed(0.55, into: panelRGB).color }
}

private struct ThemeKey: EnvironmentKey { static let defaultValue = Theme.dark }
extension EnvironmentValues {
    var theme: Theme {
        get { self[ThemeKey.self] }
        set { self[ThemeKey.self] = newValue }
    }
}

/// The bundled fonts.
@MainActor enum Fonts {
    private static var cache: [String: CTFont] = [:]

    static func register() {
        for name in ["Archivo", "Phosphor", "Phosphor-Fill"] {
            guard let url = Bundle.module.url(forResource: "Resources/\(name)", withExtension: "ttf") else {
                fatalError("the font \(name).ttf is missing from the app")
            }
            CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil)
        }
    }

    /// How wide `text` is on one line, in whole points, as SwiftUI lays it out. In less, it is cut.
    static func width(_ text: String, _ size: CGFloat, _ weight: CGFloat = 400) -> CGFloat {
        let line = CTLineCreateWithAttributedString(
            NSAttributedString(string: text, attributes: [.init(kCTFontAttributeName as String): font(size, weight)]))
        return CTLineGetTypographicBounds(line, nil, nil, nil).rounded(.up)
    }

    static func archivo(_ size: CGFloat, _ weight: CGFloat, isSlanted: Bool = false) -> Font {
        Font(font(size, weight, isSlanted: isSlanted))
    }

    /// Archivo at any weight on its variable axis.
    private static func font(_ size: CGFloat, _ weight: CGFloat, isSlanted: Bool = false) -> CTFont {
        let key = "\(size)/\(weight)/\(isSlanted)"
        if let font = cache[key] { return font }
        let weightAxis = 0x7767_6874  // "wght"
        let descriptor = CTFontDescriptorCreateWithAttributes(
            [kCTFontFamilyNameAttribute: "Archivo", kCTFontVariationAttribute: [weightAxis: weight]]
                as CFDictionary)
        // Archivo is bundled without its italics.
        var slant = CGAffineTransform(a: 1, b: 0, c: 0.2, d: 1, tx: 0, ty: 0)
        let font = isSlanted ? CTFontCreateWithFontDescriptor(descriptor, size, &slant) : CTFontCreateWithFontDescriptor(descriptor, size, nil)
        cache[key] = font
        return font
    }
}

extension View {
    @MainActor func type(_ size: CGFloat, _ weight: CGFloat = 400) -> some View {
        font(Fonts.archivo(size, weight))
    }
}

/// A Phosphor icon. It is decoration: its control carries the name.
struct Icon: View {
    enum Glyph: String {
        case left = "\u{e138}", right = "\u{e13a}", down = "\u{e136}", up = "\u{e13c}"
        case plus = "\u{e3d4}", check = "\u{e182}", star = "\u{e46a}", dots = "\u{e1fe}"
        case warning = "\u{e4e0}", info = "\u{e2ce}", close = "\u{e4f6}", spark = "\u{e6a2}"
        case project = "\u{e25a}", routine = "\u{e3f6}", goal = "\u{e47c}", action = "\u{e184}"
        case media = "\u{e3d2}", note = "\u{e3b4}", document = "\u{e23a}", books = "\u{e758}"
        case person = "\u{e4c2}", interaction = "\u{e168}", search = "\u{e30c}", link = "\u{e2e2}", archive = "\u{e00c}"
        case text = "\u{e484}", hourglass = "\u{e2b2}", clock = "\u{e19a}", bell = "\u{e0ce}", compass = "\u{e1c8}"
    }
    let glyph: Glyph
    var size: CGFloat = 13.5
    var filled = false
    var body: some View {
        Text(glyph.rawValue)
            .font(.custom(filled ? "Phosphor-Fill" : "Phosphor", fixedSize: size))
            .frame(width: size, height: size)
            .accessibilityHidden(true)
    }
}
