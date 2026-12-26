import SwiftUI

/// A part of the app that you can switch off. The app is whole without it, and it keeps no data of its own.
public enum Extension: String, CaseIterable, Sendable {
    case shortcutHints = "shortcut-hints"

    var name: String {
        switch self {
        case .shortcutHints: "Shortcut hints"
        }
    }
    var sentence: String {
        switch self {
        case .shortcutHints: "Says which keys do the same, after you use the mouse or the command palette."
        }
    }
    var isOnAtFirst: Bool {
        switch self {
        case .shortcutHints: true
        }
    }

    /// The ones that are on, from what `choices(for:)` kept. One that is newer than the last choice is as it is at first.
    public static func on(from kept: [String: Bool]) -> Set<Extension> { Set(allCases.filter { kept[$0.rawValue] ?? $0.isOnAtFirst }) }
    public static func choices(for on: Set<Extension>) -> [String: Bool] {
        Dictionary(uniqueKeysWithValues: allCases.map { ($0.rawValue, on.contains($0)) })
    }
}

/// Every extension with its switch, which works at once.
struct ExtensionsForm: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Extensions").type(20, 650).frame(height: 26).accessibilityAddTraits(.isHeader)
            ForEach(Extension.allCases, id: \.self) { item in
                HStack(spacing: 16) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(item.name).type(13.5, 600)
                        Text(item.sentence).type(12.5).foregroundStyle(theme.text2).fixedSize(horizontal: false, vertical: true)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    SegmentedControl(
                        segments: [(true, "On"), (false, "Off")], chosen: store.extensions.contains(item), size: .form, name: item.name
                    ) { store.turn(item, on: $0) }
                }
            }
            HStack {
                Spacer(minLength: 0)
                TextButton(title: "Close", size: .page, isPrimary: true) { store.dialog = nil }
            }
            .padding(.top, 6)
        }
        .type(13.5).padding(24).frame(width: 520)
        .background(theme.panel, in: .rect(cornerRadius: 14))
        .overlay { RoundedRectangle(cornerRadius: 14).strokeBorder(theme.line, lineWidth: 1) }
    }
}
