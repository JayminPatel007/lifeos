import LifeOSDomain
import SwiftUI

/// State that belongs to one view.
///
/// This would be `@State`, but that macro ships only with Xcode, and the
/// package has to build with the Command Line Tools too.
struct Local<Value, Content: View>: View {
    private final class Box: ObservableObject {
        @Published var value: Value
        init(_ value: Value) { self.value = value }
    }
    @StateObject private var box: Box
    private let content: (Binding<Value>) -> Content
    init(_ initial: @autoclosure @escaping () -> Value, @ViewBuilder content: @escaping (Binding<Value>) -> Content) {
        _box = StateObject(wrappedValue: Box(initial()))
        self.content = content
    }
    var body: some View { content($box.value) }
}

/// Like `Local`, for text that only its own button or Return saves. It stays when its screen closes.
struct Kept<Value: Equatable, Content: View>: View {
    let store: AppStore
    /// What the text is, in words to show.
    let name: String
    /// Tells apart two with the same name.
    var id = ""
    let initial: Value
    /// Whether losing the value would lose something typed.
    let isTyped: (Value) -> Bool
    /// The value, and what to call with the answer of its save. `nil` forgets the value.
    @ViewBuilder let content: (Binding<Value>, @escaping (ServerRefusal?) -> Void) -> Content

    var body: some View {
        let key = name + id, value = store.kept[key]?.value as? Value ?? initial
        content(
            Binding(
                get: { store.kept[key]?.value as? Value ?? value },
                // A field also sets its text when the keyboard leaves it.
                set: {
                    guard $0 != store.kept[key]?.value as? Value ?? value else { return }
                    store.keep(.init(name: name, value: $0, isTyped: isTyped($0)), as: key)
                }),
            { store.finish(key, $0) })
    }
}

extension View {
    /// Takes the keyboard when it appears. Asking any earlier, as in `onAppear`, does
    /// nothing, because SwiftUI cannot focus a view that it is still adding.
    func startsFocused(_ isOn: Bool, _ focus: FocusState<Bool>.Binding) -> some View {
        task { if isOn { focus.wrappedValue = true } }
    }
    /// Does what a key asked for, now or as soon as this view is there.
    func answers(_ request: AppStore.KeyRequest, of store: AppStore, _ run: @escaping () -> Void) -> some View {
        task(id: store.keyRequest == request) {
            guard store.keyRequest == request else { return }
            store.didAnswer(request)
            run()
        }
    }
    /// Keeps Tab out while a menu, dialog, or panel is over it. It looks the same, unlike with `disabled`.
    func covered(_ isCovered: Bool) -> some View { focusable(!isCovered, interactions: []) }
}

/// Tells its content whether the pointer is over it.
struct Hovering<Content: View>: View {
    @ViewBuilder let content: (Bool) -> Content
    var body: some View { Local(false) { isOn in content(isOn.wrappedValue).onHover { isOn.wrappedValue = $0 } } }
}

/// Fades to the look of a control under the pointer, unless macOS asks for less motion.
struct HoverFade: ViewModifier {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    let isHot: Bool
    func body(content: Content) -> some View {
        content.animation(reduceMotion ? nil : .linear(duration: 0.08), value: isHot)
    }
}

/// The space that menus are placed in: the whole window.
let windowSpace = "window"

/// Remembers where a control is, to open a menu under it.
struct Placed<Content: View>: View {
    private final class Box: ObservableObject { var frame = CGRect.zero }
    @StateObject private var box = Box()
    @ViewBuilder let content: (@escaping () -> CGRect) -> Content
    var body: some View {
        content { box.frame }
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(windowSpace)) } action: { box.frame = $0 }
    }
}

/// The buttons of `docs/design.md` section 8.
struct TextButton: View {
    enum Size { case line, small, footer, page }
    @Environment(\.theme) private var theme
    @Environment(\.isEnabled) private var isEnabled
    let title: String
    var size = Size.small
    var isPrimary = false
    var glyph: Icon.Glyph?
    /// What a screen reader says, when the title alone is not enough.
    var name: String?
    /// Takes all the width there is.
    var fills = false
    /// Cuts a longer title.
    var mostWidth: CGFloat = .infinity
    let action: () -> Void

    private var height: CGFloat {
        switch size {
        // Beside a line of text, with other lines close above and under it.
        case .line: 20
        case .small: 24
        case .footer: 28
        case .page: 32
        }
    }

    var body: some View {
        Hovering { hovering in
            let isHot = hovering && isEnabled
            Button(action: action) {
                HStack(spacing: 6) {
                    if let glyph { Icon(glyph: glyph, size: 12.5) }
                    if Fonts.width(title, 12.5, 600) > mostWidth {
                        Text(title).type(12.5, 600).lineLimit(1).truncationMode(.tail).frame(width: mostWidth, alignment: .leading)
                    } else {
                        Text(title).type(12.5, 600)
                    }
                }
                .fixedSize()
                // One that is off looks the same whether or not it is primary, and can still be read.
                .foregroundStyle(!isEnabled ? theme.text3 : isPrimary ? theme.onAccent : theme.text)
                .padding(.horizontal, size == .page ? 16 : 10)
                .frame(maxWidth: fills ? .infinity : nil).frame(height: height)
                .background(
                    isPrimary && isEnabled
                        ? (isHot ? theme.accentHover : theme.accent) : (isHot ? theme.raisedHover : theme.raised),
                    in: .rect(cornerRadius: 6)
                )
                .contentShape(.rect)
            }
            .buttonStyle(AsDrawn())
            .modifier(HoverFade(isHot: isHot))
            .accessibilityLabel(name ?? title)
        }
    }
}

struct IconButton: View {
    @Environment(\.theme) private var theme
    @Environment(\.isEnabled) private var isEnabled
    let name: String
    let glyph: Icon.Glyph
    var size: CGFloat = 28
    let action: () -> Void
    var body: some View {
        Hovering { hovering in
            Button(action: action) {
                Icon(glyph: glyph).foregroundStyle(isEnabled ? theme.text : theme.text3).frame(width: size, height: size)
                    .background(hovering && isEnabled ? theme.raisedHover : theme.raised, in: .rect(cornerRadius: 6))
                    .contentShape(.rect)
            }
            .buttonStyle(AsDrawn())
            .modifier(HoverFade(isHot: hovering))
            .accessibilityLabel(name)
        }
    }
}

/// Leaves the look to the label. The plain style makes a button that is off so pale that it cannot be read.
struct AsDrawn: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View { configuration.label }
}

/// Anything that can be clicked and draws itself. It takes the size of its label.
struct PlainButton<Label: View>: View {
    let name: String?
    /// The label shows by itself that the button is off.
    let drawsOff: Bool
    let action: () -> Void
    @ViewBuilder let label: Label
    init(_ name: String? = nil, drawsOff: Bool = false, action: @escaping () -> Void, @ViewBuilder label: () -> Label) {
        (self.name, self.drawsOff, self.action, self.label) = (name, drawsOff, action, label())
    }
    var body: some View {
        let button = Button(action: action) { label.contentShape(.rect) }
        if drawsOff { named(button.buttonStyle(AsDrawn())) } else { named(button.buttonStyle(.plain)) }
    }
    @ViewBuilder private func named(_ button: some View) -> some View {
        if let name { button.accessibilityLabel(name) } else { button }
    }
}

/// A button that opens a menu under itself.
struct MenuButton<Label: View>: View {
    let name: String
    let open: (CGRect) -> Void
    @ViewBuilder let label: Label
    var body: some View {
        Placed { frame in PlainButton(name) { open(frame()) } label: { label } }
    }
}

struct Checkbox: View {
    @Environment(\.theme) private var theme
    @Environment(\.isEnabled) private var isEnabled
    let name: String
    let isOn: Bool
    var isSaving = false
    let action: () -> Void
    var body: some View {
        Hovering { hovering in
            Button(action: action) {
                RoundedRectangle(cornerRadius: 4)
                    .fill(isOn ? theme.done : .clear)
                    .strokeBorder(isOn ? theme.done : hovering && isEnabled ? theme.text : theme.text3, lineWidth: 1.5)
                    .overlay { if isOn { Icon(glyph: .check, size: 11).foregroundStyle(theme.bg) } }
                    .frame(width: 16, height: 16)
                    // The clickable area is 28 square, and the layout stays 16.
                    .padding(6).contentShape(.rect).padding(-6)
            }
            .buttonStyle(AsDrawn())
            .opacity(isSaving ? 0.45 : 1)
            .disabled(isSaving)
            .accessibilityLabel(name)
            .accessibilityValue(isOn ? "done" : "open")
        }
    }
}

struct SegmentedControl<Value: Hashable>: View {
    @Environment(\.theme) private var theme
    @Environment(\.isEnabled) private var isEnabled
    struct Size {
        let height, padding, radius, track, weight, chosenWeight: CGFloat
        static var large: Size { Size(height: 28, padding: 16, radius: 6, track: 8, weight: 500, chosenWeight: 650) }
        static var form: Size { Size(height: 30, padding: 14, radius: 4, track: 6, weight: 400, chosenWeight: 600) }
        static var filter: Size { Size(height: 26, padding: 13, radius: 4, track: 6, weight: 400, chosenWeight: 600) }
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
                    PlainButton(name.isEmpty ? segment.title : "\(name) \(segment.title)", drawsOff: true) {
                        choose(segment.value)
                    } label: {
                        Text(segment.title).type(13.5, isOn ? size.chosenWeight : size.weight).fixedSize()
                            .foregroundStyle(isOn ? theme.onAccent : hovering && isEnabled ? theme.text : theme.text2)
                            .padding(.horizontal, size.padding).frame(height: size.height)
                            .background(isOn ? (isEnabled ? theme.accent : theme.text2) : .clear, in: .rect(cornerRadius: size.radius))
                    }
                    .accessibilityAddTraits(isOn ? .isSelected : [])
                }
            }
        }
        .padding(size.height == 30 ? 3 : 2)
        .background(theme.raised, in: .rect(cornerRadius: size.track))
    }
}

/// Up to five, such as an energy of 3.
struct Dots: View {
    let point: Int
    var body: some View {
        HStack(spacing: 4) { ForEach(1...5, id: \.self) { Dot(isOn: $0 <= point) } }
    }
}

/// Full up to the point that was chosen, and a ring after it.
struct Dot: View {
    @Environment(\.theme) private var theme
    let isOn: Bool
    var size: CGFloat = 9
    var body: some View {
        Circle().fill(isOn ? theme.accent : .clear)
            .strokeBorder(isOn ? theme.accent : theme.text3, lineWidth: size > 9 ? 1.5 : 1)
            .frame(width: size, height: size)
    }
}

struct Stars: View {
    @Environment(\.theme) private var theme
    let rating: Int
    var body: some View {
        HStack(spacing: 1) {
            ForEach(1...5, id: \.self) { Icon(glyph: .star, size: 12, filled: $0 <= rating) }
        }
        .foregroundStyle(theme.star)
        .accessibilityElement(children: .ignore).accessibilityLabel("Rated \(rating) of 5")
    }
}

// MARK: Fields

/// Text to type in, without a box. It draws its placeholder itself: the system gives one a gray
/// of its own, whatever color it is asked for, and an even paler one while the field has the keyboard.
struct PlainField: View {
    @Environment(\.theme) private var theme
    @Environment(\.isEnabled) private var isEnabled
    let name: String
    @Binding var text: String
    let prompt: String
    var axis = Axis.horizontal
    var alignment = TextAlignment.leading
    var color: Color?
    var body: some View {
        TextField(name, text: $text, prompt: Text(verbatim: ""), axis: axis)
            .textFieldStyle(.plain).multilineTextAlignment(alignment)
            .foregroundStyle(isEnabled ? color ?? theme.text : theme.text2)
            .frame(maxWidth: .infinity)
            .background(alignment: alignment == .trailing ? .topTrailing : .topLeading) {
                if text.isEmpty {
                    Text(prompt).foregroundStyle(theme.text3).lineLimit(1).truncationMode(.tail).accessibilityHidden(true)
                }
            }
            .accessibilityLabel(name).accessibilityHint(prompt == name ? "" : prompt)
    }
}

/// A field's box: 36 high on `raised`, with the ring and the outline of its state.
struct FieldBox: ViewModifier {
    @Environment(\.theme) private var theme
    let isFocused, isInvalid: Bool
    func body(content: Content) -> some View {
        content.background(theme.raised, in: .rect(cornerRadius: 8))
            .overlay { if isInvalid { RoundedRectangle(cornerRadius: 8).strokeBorder(theme.error, lineWidth: 1.5) } }
            .overlay {
                if isFocused { RoundedRectangle(cornerRadius: 11).strokeBorder(theme.accent, lineWidth: 2).padding(-3) }
            }
    }
}

struct Field: View {
    @Environment(\.theme) private var theme
    @FocusState private var isFocused: Bool
    let name: String
    @Binding var text: String
    var prompt = ""
    var isInvalid = false
    var height: CGFloat = 36
    /// Takes the keyboard when it appears.
    var startsFocused = false
    /// Shows all of a long text, on as many lines as it takes. Return is still for `submit`.
    var grows = false
    /// What `SaveStatus` says, at the right in the field.
    var status: String?
    /// Before `leave`, so that a closure after the parentheses is for Return.
    var submit: () -> Void = {}
    /// For text that saves when the keyboard leaves the field. Return leaves it.
    var leave: (() -> Void)?

    var body: some View {
        HStack(spacing: 8) {
            PlainField(name: name, text: $text, prompt: prompt, axis: grows ? .vertical : .horizontal)
                .type(13.5).focused($isFocused)
                .onSubmit {
                    submit()
                    if leave != nil { isFocused = false }
                }
            SaveStatus(text: status)
        }
        .padding(.horizontal, height < 36 ? 7 : 12).padding(.vertical, grows ? 9 : 0)
        .frame(minHeight: height, maxHeight: grows ? nil : height)
        .modifier(FieldBox(isFocused: isFocused, isInvalid: isInvalid))
        .startsFocused(startsFocused, $isFocused)
        .onChange(of: isFocused) { if !isFocused { leave?() } }
    }
}

/// "Saved" for a moment, or "Not saved yet" when a save failed or has to wait.
struct SaveStatus: View {
    @Environment(\.theme) private var theme
    let text: String?
    var body: some View {
        if let text { Text(text).type(12.5).foregroundStyle(theme.text2).fixedSize() }
    }
}

/// Text of several lines. It grows with what is typed.
struct TextArea: View {
    @Environment(\.theme) private var theme
    @FocusState private var isFocused: Bool
    let name: String
    @Binding var text: String
    var prompt = ""
    var lines = 4
    /// With more, it scrolls.
    var mostLines: Int?
    /// Takes all the height there is, and scrolls.
    var fills = false
    var isReadOnly = false
    /// Takes the keyboard when it appears.
    var startsFocused = false
    /// macOS would turn `---` into a dash, and a table in Markdown needs the hyphens.
    var isMarkdown = false
    var leave: () -> Void = {}

    var body: some View {
        Group {
            if fills {
                Color.clear.frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                // Has the height that the text needs, which the editor then fills.
                Text(text + " ").lineLimit(mostLines).lineSpacing(3).padding(.vertical, 10).padding(.horizontal, 12)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, minHeight: CGFloat(lines) * 20 + 20, alignment: .topLeading).hidden()
            }
        }
        .overlay {
            ZStack(alignment: .topLeading) {
                Color.clear
                if isReadOnly {
                    Text(text.isEmpty ? "Nothing written." : text).lineSpacing(3)
                        .foregroundStyle(text.isEmpty ? theme.text3 : theme.text)
                        .padding(.vertical, 10).padding(.horizontal, 12).textSelection(.enabled)
                } else {
                    if text.isEmpty {
                        Text(prompt).foregroundStyle(theme.text3).padding(.vertical, 10).padding(.horizontal, 12)
                            .accessibilityHidden(true)
                    }
                    TextEditor(text: $text).lineSpacing(3).focused($isFocused).accessibilityLabel(name)
                        .scrollContentBackground(.hidden).scrollIndicators(.never)
                        // A text editor insets its text by 5.
                        .padding(.vertical, 10).padding(.horizontal, 7)
                }
            }
        }
        .type(13.5).foregroundStyle(theme.text)
        .modifier(FieldBox(isFocused: isFocused, isInvalid: false))
        .startsFocused(startsFocused, $isFocused)
        .onChange(of: isFocused) {
            if !isFocused {
                leave()
            } else if isMarkdown {
                // The text view has the keyboard only after this update.
                DispatchQueue.main.async {
                    for window in NSApp.windows {
                        guard let editor = window.firstResponder as? NSTextView, !editor.isFieldEditor else { continue }
                        editor.isAutomaticDashSubstitutionEnabled = false
                    }
                }
            }
        }
    }
}

/// A field with a caret that opens a menu of choices.
struct SelectField: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let name: String
    let chosen: String
    let choices: [Choice]
    var body: some View {
        MenuButton(name: name) { store.show(.choices(choices), under: $0) } label: {
            HStack(spacing: 8) {
                Text(chosen).type(13.5).lineLimit(1).truncationMode(.tail).frame(maxWidth: .infinity, alignment: .leading)
                Icon(glyph: .down)
            }
            .foregroundStyle(theme.text).padding(.horizontal, 12).frame(height: 36)
            .background(theme.raised, in: .rect(cornerRadius: 8))
        }
        .accessibilityValue(chosen)
    }
}

/// The small select inside another field.
struct InlineSelect: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let name: String
    let chosen: String
    let choices: [Choice]
    var body: some View {
        MenuButton(name: name) { store.show(.choices(choices), under: $0) } label: {
            HStack(spacing: 3) {
                Text(chosen).type(13.5).lineLimit(1).truncationMode(.tail)
                Icon(glyph: .down)
            }
            .foregroundStyle(theme.text2)
        }
        .frame(maxWidth: 130).fixedSize()
        .accessibilityValue(chosen)
    }
}

/// "New Topic" and "New person": a field whose Enter starts something.
struct AddField: View {
    @Environment(\.theme) private var theme
    @FocusState private var isFocused: Bool
    let store: AppStore
    let name: String
    let submit: (String) -> Void
    var body: some View {
        Kept(store: store, name: name, initial: "", isTyped: { !$0.isEmpty }) { text, finish in
            HStack(spacing: 11) {
                Icon(glyph: .plus).foregroundStyle(theme.text3)
                PlainField(name: name, text: text, prompt: name).type(13.5).focused($isFocused)
                    .onSubmit {
                        submit(text.wrappedValue)
                        finish(nil)
                    }
            }
            .padding(.horizontal, 12).frame(minWidth: 200, maxWidth: 330).frame(height: 36)
            .modifier(FieldBox(isFocused: isFocused, isInvalid: false))
        }
    }
}

/// What is wrong, under a field.
struct ErrorLine: View {
    @Environment(\.theme) private var theme
    let text: String
    init(_ text: String) { self.text = text }
    var body: some View {
        HStack(spacing: 5) {
            Icon(glyph: .warning, size: 12.5)
            Text(text).type(12.5)
        }
        .foregroundStyle(theme.error).accessibilityElement(children: .combine)
    }
}

// MARK: Topics

/// The Topics to choose from, and a way to add one that is missing.
struct TopicPicker: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    /// Tells it from another picker on the screen.
    let name: String
    let chosen: [RecordID<Topic>]
    /// Adds the Topic, or takes it off.
    let toggle: (RecordID<Topic>) -> Void
    var body: some View {
        let isFull = chosen.count >= Topic.maxPerItem
        Flow(spacing: 6) {
            ForEach(store.life?.topics ?? []) { topic in
                let isOn = chosen.contains(topic.id), isOff = !isOn && isFull
                PlainButton(topic.title, drawsOff: true) {
                    toggle(topic.id)
                } label: {
                    HStack(spacing: 6) {
                        if isOn { Icon(glyph: .check, size: 13) }
                        Text(topic.title).type(13, isOn ? 600 : 400).lineLimit(1)
                    }
                    .foregroundStyle(isOn ? theme.onAccent : isOff ? theme.text3 : theme.text2)
                    .padding(.horizontal, 11).frame(height: 28)
                    .background {
                        RoundedRectangle(cornerRadius: 6).fill(isOn ? theme.accent : .clear)
                            .strokeBorder(isOn ? .clear : isOff ? theme.line : theme.text3, lineWidth: 1)
                    }
                }
                .disabled(isOff)
                .accessibilityAddTraits(isOn ? .isSelected : [])
            }
            if store.newTopic?.picker == name { newTitle } else {
                PlainButton("New Topic", drawsOff: true) { store.newTopic = .init(picker: name) } label: {
                    HStack(spacing: 6) {
                        Icon(glyph: .plus, size: 13)
                        Text("New Topic").type(13)
                    }
                    .foregroundStyle(isFull ? theme.text3 : theme.text2).padding(.horizontal, 11).frame(height: 28)
                    .background(isFull ? .clear : theme.raised, in: .rect(cornerRadius: 6))
                }
                .disabled(isFull || store.isUnreachable)
            }
        }
        if store.newTopic?.picker == name, store.isRefused(.newTopic), let failure = store.failure { ErrorLine(failure.message) }
    }

    /// Return makes the Topic and chooses it.
    private var newTitle: some View {
        Field(
            name: "Title of the new Topic",
            text: Binding(
                get: { store.newTopic?.title ?? "" },
                set: { if $0 != store.newTopic?.title, store.newTopic?.picker == name { store.newTopic = .init(picker: name, title: $0) } }),
            prompt: "New Topic, then Return", isInvalid: store.isRefused(.newTopic), height: 28, startsFocused: true
        ) {
            Task { await store.addTopic { if !chosen.contains($0) { toggle($0) } } }
        }
        .frame(width: 180)
    }
}

/// A Topic that opens its page.
struct TopicTags: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let topics: [RecordID<Topic>]
    var body: some View {
        Flow(spacing: 6) {
            ForEach(store.life?.topics.filter { topics.contains($0.id) } ?? []) { topic in
                PlainButton("Topic \(topic.title)") { store.go(.topic(topic.id)) } label: {
                    Text(topic.title).type(13.5, 550).foregroundStyle(theme.text).lineLimit(1)
                        .padding(.horizontal, 9).frame(height: 24)
                        .background(theme.raised, in: .rect(cornerRadius: 5))
                }
            }
        }
    }
}

/// Puts views side by side, and starts a new row when one does not fit.
struct Flow: Layout {
    var spacing: CGFloat
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        arrange(subviews, width: proposal.width ?? .infinity).size
    }
    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (view, point) in zip(subviews, arrange(subviews, width: bounds.width).points) {
            view.place(at: CGPoint(x: bounds.minX + point.x, y: bounds.minY + point.y), proposal: .unspecified)
        }
    }
    private func arrange(_ subviews: Subviews, width: CGFloat) -> (points: [CGPoint], size: CGSize) {
        var points: [CGPoint] = [], x: CGFloat = 0, y: CGFloat = 0, row: CGFloat = 0, widest: CGFloat = 0
        for view in subviews {
            let size = view.sizeThatFits(.unspecified)
            if x > 0, x + size.width > width { (x, y, row) = (0, y + row + spacing, 0) }
            points.append(CGPoint(x: x, y: y))
            x += size.width + spacing
            (row, widest) = (max(row, size.height), max(widest, x - spacing))
        }
        return (points, CGSize(width: widest, height: y + row))
    }
}

/// As high as its content, and never higher than the room there is. What does not fit scrolls.
struct FittingScroll<Content: View>: View {
    /// Room around the content for the focus rings, which a part that scrolls would cut off.
    var margin: CGFloat = 0
    @ViewBuilder let content: Content
    var body: some View {
        Fitting { ScrollView(.vertical) { content.padding(margin) }.scrollBounceBehavior(.basedOnSize).scrollIndicatorsFlash(onAppear: true) }.padding(-margin)
    }
    private struct Fitting: Layout {
        func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
            let whole = subviews[0].sizeThatFits(ProposedViewSize(width: proposal.width, height: nil))
            return CGSize(width: whole.width, height: min(whole.height, proposal.height ?? .infinity))
        }
        func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
            subviews[0].place(at: bounds.origin, proposal: ProposedViewSize(bounds.size))
        }
    }
}

// MARK: Shapes that several screens share

/// Dashed: nothing serves this.
struct DryOutline: ViewModifier {
    @Environment(\.theme) private var theme
    func body(content: Content) -> some View {
        content.overlay {
            RoundedRectangle(cornerRadius: 10)
                .strokeBorder(theme.attention, style: StrokeStyle(lineWidth: 1.5, dash: [4.5, 3]))
        }
    }
}

/// A Goal as a card, with room for more at its right.
struct GoalCardBox<Trailing: View>: View {
    @Environment(\.theme) private var theme
    let small, title, status: String
    let hue: Hue?
    var isHot = false
    var isDry = false
    /// The Project that is due, in a line of its own under the rest.
    var due: ProjectDue?
    /// What the Goal's Tracker says, in the last line.
    var measure: String?
    /// What the first line leaves free at its end, for a button over the card.
    var room: CGFloat = 0
    @ViewBuilder let trailing: Trailing

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 2) {
                    if !small.isEmpty { Text(small).type(12).foregroundStyle(theme.text2).frame(height: 15).padding(.trailing, room) }
                    if !title.isEmpty { Text(title).type(14.5, 650).frame(height: 18).help(title) }
                    Text(status).type(13.5).foregroundStyle(isDry ? theme.attention : theme.text2).frame(height: 18)
                }
                .lineLimit(1).truncationMode(.tail).frame(maxWidth: .infinity, alignment: .leading)
                trailing
            }
            if let due {
                Text(due.text).type(13.5).foregroundStyle(due.isLate ? theme.attention : theme.text)
                    .lineLimit(1).truncationMode(.middle).frame(height: 18).help(due.text)
            }
            if let measure {
                Text(measure).type(13.5).lineLimit(1).truncationMode(.tail).frame(height: 18).help(measure)
            }
        }
        .padding(.horizontal, 15.5).frame(maxWidth: .infinity, maxHeight: .infinity)
        .background {
            if !isDry, let hue {
                RoundedRectangle(cornerRadius: 10).fill(theme.card(hue))
                    .strokeBorder(isHot ? theme.hue(hue) : theme.edge(hue), lineWidth: 1.5)
            }
        }
        .modifier(OptionalDry(isDry: isDry))
    }
    private struct OptionalDry: ViewModifier {
        let isDry: Bool
        func body(content: Content) -> some View {
            if isDry { content.modifier(DryOutline()) } else { content }
        }
    }
}

/// A heading with its count.
struct Heading: View {
    @Environment(\.theme) private var theme
    let title: String
    var count = ""
    init(_ title: String, _ count: String = "") { (self.title, self.count) = (title, count) }
    init(_ title: String, _ count: Int) { (self.title, self.count) = (title, "\(count)") }
    var body: some View {
        HStack(spacing: 8) {
            Text(title).type(14, 650)
            Text(count).type(14).foregroundStyle(theme.text3)
        }
        .frame(height: 18).accessibilityElement(children: .combine)
    }
}

extension View {
    /// Puts a view at a point of a drawn screen. The `ZStack` around it must
    /// align to the top leading corner.
    func at(_ x: CGFloat, _ y: CGFloat, _ width: CGFloat? = nil, _ height: CGFloat? = nil, _ alignment: SwiftUI.Alignment = .leading)
        -> some View
    {
        frame(width: width, height: height, alignment: alignment).offset(x: x, y: y)
    }
    /// The patch of background behind a label that crosses a line.
    func patch(_ color: Color) -> some View { padding(.horizontal, 6).background(color) }
}
