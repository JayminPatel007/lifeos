import LifeOSDomain
import SwiftUI

/// Every command, by a few letters of its name. `docs/design.md` section 8.
struct CommandPalette: View {
    @Environment(\.theme) private var theme
    @FocusState private var isFocused: Bool
    let store: AppStore
    private static let row: CGFloat = 36, heading: CGFloat = 30, mostRows: CGFloat = 10

    var body: some View {
        let commands = store.paletteCommands, highlighted = store.highlighted(in: commands)
        ZStack(alignment: .top) {
            Color.clear.contentShape(.rect).onTapGesture { store.closePalette() }.accessibilityHidden(true)
            VStack(spacing: 0) {
                HStack(spacing: 9) {
                    Icon(glyph: .search).foregroundStyle(theme.text3)
                    PlainField(
                        name: "Command Palette", text: Binding(get: { store.palette?.text ?? "" }, set: { store.palette?.text = $0 }),
                        prompt: store.palette?.question?.prompt ?? "Type a command"
                    )
                    .type(15).focused($isFocused)
                }
                .padding(.horizontal, 16).frame(height: 48)
                if !commands.isEmpty || store.paletteProblem != nil { theme.line.frame(height: 1) }
                if let problem = store.paletteProblem {
                    ErrorLine(problem).padding(.horizontal, 16).frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
                }
                ScrollViewReader { reader in
                    ScrollView { list(commands, highlighted) }.frame(height: height(of: commands))
                        .onChange(of: highlighted?.id) { _, id in
                            guard let highlighted, let id else { return }
                            reader.scrollTo(id)
                            AccessibilityNotification.Announcement(spoken(highlighted)).post()
                        }
                }
            }
            .frame(width: 560).clipShape(.rect(cornerRadius: 12))
            .background(theme.panel, in: .rect(cornerRadius: 12))
            .overlay { RoundedRectangle(cornerRadius: 12).strokeBorder(theme.text3, lineWidth: 1) }
            // Clicks between the rows stay in the palette.
            .contentShape(.rect).onTapGesture {}
            .padding(.top, 60)
        }
        .startsFocused(true, $isFocused)
        .onChange(of: store.palette?.question?.prompt) { _, prompt in
            AccessibilityNotification.Announcement(prompt ?? "Type a command").post()
        }
    }

    /// The best match is first, whatever its group. An answer has no group.
    private var isPlain: Bool { store.palette?.isTyped == true || store.palette?.question != nil }

    /// As high as its rows, up to ten of them. The rest scrolls.
    private func height(of commands: [PaletteCommand]) -> CGFloat {
        guard !commands.isEmpty else { return 0 }
        let headings = isPlain ? 0 : Set(commands.map(\.group)).count
        return min(CGFloat(commands.count) * Self.row + CGFloat(headings) * Self.heading, Self.mostRows * Self.row) + 12
    }

    /// Under headings before anything is typed. Only the rows in sight are drawn, because there can be hundreds of backups.
    private func list(_ commands: [PaletteCommand], _ highlighted: PaletteCommand?) -> some View {
        LazyVStack(alignment: .leading, spacing: 0) {
            if isPlain {
                ForEach(commands) { row($0, isOn: $0.id == highlighted?.id) }
            } else {
                ForEach(PaletteCommand.Group.allCases.filter { group in commands.contains { $0.group == group } }, id: \.self) { group in
                    // The selection has its own name for a heading.
                    Text(commands.first { $0.group == group && group == .selection }?.subject ?? group.rawValue).lineLimit(1)
                        .type(12.5, 600).foregroundStyle(theme.text2).accessibilityAddTraits(.isHeader)
                        .padding(.horizontal, 10).padding(.top, 8).frame(height: Self.heading)
                    ForEach(commands.filter { $0.group == group }) { row($0, isOn: $0.id == highlighted?.id) }
                }
            }
        }
        .padding(6)
    }

    private func row(_ command: PaletteCommand, isOn: Bool) -> some View {
        let canRun = store.canRun(command)
        return Hovering { hovering in
            PlainButton(command.title, drawsOff: true) { store.run(command) } label: {
                HStack(spacing: 12) {
                    let title = Text(command.title).type(13.5, isOn ? 600 : 400).foregroundStyle(canRun ? theme.text : theme.text2).lineLimit(1)
                    if command.subject.isEmpty {
                        title.truncationMode(.tail).frame(maxWidth: .infinity, alignment: .leading)
                    } else {
                        title.truncationMode(.tail).layoutPriority(1)
                        // Before anything is typed, the heading says it for the selection.
                        Text(isPlain || command.group != .selection ? command.subject : "").type(12.5).foregroundStyle(theme.text2)
                            .lineLimit(1).truncationMode(.tail).frame(maxWidth: .infinity, alignment: .trailing)
                    }
                    Text(note(command)).type(12.5).foregroundStyle(theme.text2).fixedSize()
                }
                .padding(.horizontal, 10).frame(height: Self.row)
                .background(isOn ? theme.raisedHover : hovering && canRun ? theme.raised : .clear, in: .rect(cornerRadius: 6))
            }
            .disabled(!canRun)
            .accessibilityValue(spokenNote(command)).accessibilityAddTraits(isOn ? .isSelected : [])
        }
        .id(command.id)
    }

    /// What is at the right of a row.
    private func note(_ command: PaletteCommand) -> String {
        store.canRun(command) ? command.shortcut?.text ?? command.note : "Server unreachable"
    }
    private func spoken(_ command: PaletteCommand) -> String {
        [command.title, spokenNote(command)].filter { !$0.isEmpty }.joined(separator: ", ")
    }
    private func spokenNote(_ command: PaletteCommand) -> String {
        [command.subject, note(command)].filter { !$0.isEmpty }.joined(separator: ", ")
    }
}
