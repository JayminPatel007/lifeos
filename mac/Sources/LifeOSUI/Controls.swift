import SwiftUI

/// Tells its content whether the pointer is over it.
///
/// This would be `@State`, but that macro ships only with Xcode, and the
/// package has to build with the Command Line Tools too.
struct Hovering<Content: View>: View {
    private final class Flag: ObservableObject { @Published var isOn = false }
    @StateObject private var flag = Flag()
    private let content: (Bool) -> Content
    init(@ViewBuilder content: @escaping (Bool) -> Content) { self.content = content }
    var body: some View { content(flag.isOn).onHover { flag.isOn = $0 } }
}

/// The small and icon buttons of `docs/design.md` section 8.
struct RaisedButton<Label: View>: View {
    @Environment(\.theme) private var theme
    @Environment(\.isEnabled) private var isEnabled
    let name: String
    let action: () -> Void
    @ViewBuilder let label: Label

    var body: some View {
        Hovering { hovering in
            Button(action: action) {
                label.foregroundStyle(theme.text)
                    .background(hovering ? theme.raisedHover : theme.raised, in: .rect(cornerRadius: 6))
                    .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .opacity(isEnabled ? 1 : 0.45)
            .accessibilityLabel(name)
        }
    }
}

struct IconButton: View {
    let name: String
    let glyph: Icon.Glyph
    let action: () -> Void
    var body: some View {
        RaisedButton(name: name, action: action) { Icon(glyph: glyph).frame(width: 28, height: 28) }
    }
}

struct TextButton: View {
    let title: String
    let action: () -> Void
    var body: some View {
        RaisedButton(name: title, action: action) {
            Text(title).type(12.5, 600).padding(.horizontal, 10).frame(height: 24)
        }
    }
}

struct Checkbox: View {
    @Environment(\.theme) private var theme
    let name: String
    let isOn: Bool
    let isSaving: Bool
    let action: () -> Void
    var body: some View {
        Hovering { hovering in
            Button(action: action) {
                RoundedRectangle(cornerRadius: 4)
                    .fill(isOn ? theme.done : .clear)
                    .strokeBorder(isOn ? theme.done : hovering ? theme.text : theme.text3, lineWidth: 1.5)
                    .overlay { if isOn { Icon(glyph: .check, size: 11).foregroundStyle(theme.bg) } }
                    .frame(width: 16, height: 16)
                    // The clickable area is 28 square, and the layout stays 16.
                    .padding(6).contentShape(.rect).padding(-6)
            }
            .buttonStyle(.plain)
            .opacity(isSaving ? 0.45 : 1)
            .disabled(isSaving)
            .accessibilityLabel(name)
            .accessibilityValue(isOn ? "done" : "open")
        }
    }
}

struct SegmentedControl<Value: Hashable>: View {
    @Environment(\.theme) private var theme
    struct Size {
        let height, padding, radius, track, weight, chosenWeight: CGFloat
        static var large: Size { Size(height: 28, padding: 16, radius: 6, track: 8, weight: 500, chosenWeight: 650) }
        static var small: Size { Size(height: 22, padding: 10, radius: 4, track: 6, weight: 400, chosenWeight: 600) }
    }
    let segments: [(value: Value, title: String)]
    let chosen: Value?
    let size: Size
    /// Goes before each segment's title in its name, such as "Ran".
    var name = ""
    let choose: (Value) -> Void

    var body: some View {
        HStack(spacing: 0) {
            ForEach(segments, id: \.value) { segment in
                let isOn = segment.value == chosen
                Hovering { hovering in
                    Button { choose(segment.value) } label: {
                        Text(segment.title).type(13.5, isOn ? size.chosenWeight : size.weight)
                            .foregroundStyle(isOn ? theme.onAccent : hovering ? theme.text : theme.text2)
                            .padding(.horizontal, size.padding).frame(height: size.height)
                            .background(isOn ? theme.accent : .clear, in: .rect(cornerRadius: size.radius))
                            .contentShape(.rect)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(name.isEmpty ? segment.title : "\(name) \(segment.title)")
                    .accessibilityAddTraits(isOn ? .isSelected : [])
                }
            }
        }
        .padding(2)
        .background(theme.raised, in: .rect(cornerRadius: size.track))
    }
}
