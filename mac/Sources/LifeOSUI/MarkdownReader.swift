import SwiftUI

/// A Markdown text set for reading, which scrolls. `docs/design.md` section 9.5.
struct MarkdownReader: View {
    let text: String

    var body: some View {
        let page = MarkdownPage(text)
        ScrollViewReader { reader in
            ScrollingContent { _ in
                VStack(alignment: .leading, spacing: 16) {
                    ForEach(page.blocks.indices, id: \.self) { index in
                        MarkdownBlock(block: page.blocks[index], isFirst: index == 0).id(index)
                    }
                    if !page.notes.isEmpty { MarkdownNotes(page: page) }
                }
                .frame(maxWidth: 660, alignment: .leading).frame(maxWidth: .infinity).padding(.vertical, 32)
                .textSelection(.enabled)
            }
            .environment(
                \.openURL,
                OpenURLAction { url in
                    guard url.scheme == nil, let name = url.fragment(percentEncoded: false) else { return .systemAction }
                    if let place = page.targets[name] { reader.scrollTo(place, anchor: UnitPoint(x: 0, y: 0.04)) }
                    return .handled
                })
        }
    }
}

private struct MarkdownNotes: View {
    @Environment(\.theme) private var theme
    let page: MarkdownPage
    var body: some View {
        theme.line.frame(height: 1).padding(.top, 16)
        ForEach(page.notes.indices, id: \.self) { index in
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text("\(index + 1).").monospacedDigit().foregroundStyle(theme.text2)
                MarkdownBlocks(blocks: page.notes[index], size: 14)
                if page.targets["fnref-\(index + 1)"] != nil { BackToText(number: index + 1) }
            }
            .type(14)
            .id(page.blocks.count + index)
        }
    }
}

private struct BackToText: View {
    @Environment(\.openURL) private var openURL
    let number: Int
    var body: some View {
        IconButton(name: "Back to the text of footnote \(number)", glyph: .up) { openURL(URL(string: "#fnref-\(number)")!) }
    }
}

private struct MarkdownBlocks: View {
    let blocks: [MarkdownPage.Block]
    var size: CGFloat = 16
    var spacing: CGFloat = 10
    var body: some View {
        VStack(alignment: .leading, spacing: spacing) {
            ForEach(blocks.indices, id: \.self) { MarkdownBlock(block: blocks[$0], isFirst: $0 == 0, size: size) }
        }
    }
}

private struct MarkdownBlock: View {
    @Environment(\.theme) private var theme
    let block: MarkdownPage.Block
    let isFirst: Bool
    var size: CGFloat = 16

    var body: some View {
        switch block {
        case .heading(let level, let spans):
            SpanText(spans: spans, size: [26, 22, 18, 16, 14.5, 14][level - 1], weight: 650)
                .padding(.top, isFirst ? 0 : level < 3 ? 14 : 8)
                .accessibilityAddTraits(.isHeader)
        case .paragraph(let spans): SpanText(spans: spans, size: size)
        case .code(let code):
            Text(code).font(.system(size: size - 2.5, design: .monospaced)).lineSpacing(4)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, 12).padding(.horizontal, 14)
                .background(theme.raised, in: .rect(cornerRadius: 8))
        case .quote(let blocks):
            MarkdownBlocks(blocks: blocks, size: size).foregroundStyle(theme.text2).padding(.leading, 18)
                .overlay(alignment: .leading) { theme.text3.frame(width: 2) }
        case .list(let items):
            VStack(alignment: .leading, spacing: 6) {
                ForEach(items.indices, id: \.self) { index in
                    HStack(alignment: .firstTextBaseline, spacing: 8) {
                        MarkerView(marker: items[index].marker, size: size)
                        MarkdownBlocks(blocks: items[index].blocks, size: size, spacing: 6)
                    }
                }
            }
        case .definitions(let definitions):
            VStack(alignment: .leading, spacing: 12) {
                ForEach(definitions.indices, id: \.self) { index in
                    VStack(alignment: .leading, spacing: 4) {
                        let definition = definitions[index]
                        ForEach(definition.terms.indices, id: \.self) { SpanText(spans: definition.terms[$0], size: size, weight: 650) }
                        ForEach(definition.meanings.indices, id: \.self) {
                            SpanText(spans: definition.meanings[$0], size: size).padding(.leading, 24)
                        }
                    }
                }
            }
        case .table(let table): MarkdownTable(table: table, size: size)
        case .rule: theme.line.frame(height: 1).padding(.vertical, 8)
        }
    }
}

private struct MarkerView: View {
    @Environment(\.theme) private var theme
    let marker: MarkdownPage.Marker
    let size: CGFloat
    var body: some View {
        switch marker {
        case .bullet: Text("•").type(size).foregroundStyle(theme.text2).frame(width: 18).accessibilityHidden(true)
        case .number(let number):
            Text("\(number).").type(size).foregroundStyle(theme.text2).frame(minWidth: 18, alignment: .trailing)
        case .task(let isDone):
            // It shows what the text says. The text is changed with Edit, so this is no button.
            RoundedRectangle(cornerRadius: 4)
                .fill(isDone ? theme.done : .clear)
                .strokeBorder(isDone ? theme.done : theme.text3, lineWidth: 1.5)
                .overlay { if isDone { Icon(glyph: .check, size: 11).foregroundStyle(theme.bg) } }
                .frame(width: 16, height: 16).frame(width: 18)
                .alignmentGuide(.firstTextBaseline) { $0[.bottom] - 3 }
                .accessibilityElement().accessibilityLabel(isDone ? "Done" : "Open")
        }
    }
}

private struct MarkdownTable: View {
    @Environment(\.theme) private var theme
    let table: MarkdownPage.Table
    let size: CGFloat
    var body: some View {
        Grid(alignment: .topLeading, horizontalSpacing: 24, verticalSpacing: 8) {
            row(table.header, weight: 650)
            ForEach(table.rows.indices, id: \.self) { index in
                (index == 0 ? theme.text3 : theme.line).frame(height: 1).gridCellUnsizedAxes(.horizontal)
                row(table.rows[index], weight: 400)
            }
        }
    }
    private func row(_ cells: [[MarkdownPage.Span]], weight: CGFloat) -> some View {
        GridRow {
            ForEach(cells.indices, id: \.self) { column in
                let edge = column < table.edges.count ? table.edges[column] : .leading
                SpanText(spans: cells[column], size: size - 1, weight: weight)
                    .multilineTextAlignment(edge == .leading ? .leading : edge == .center ? .center : .trailing)
                    .gridColumnAlignment(edge == .leading ? .leading : edge == .center ? .center : .trailing)
            }
        }
    }
}

private struct SpanText: View {
    @Environment(\.theme) private var theme
    let spans: [MarkdownPage.Span]
    let size: CGFloat
    var weight: CGFloat = 400

    var body: some View {
        Text(spans.reduce(into: AttributedString()) { $0 += attributed($1) })
            .type(size, weight).lineSpacing(size * 0.44).fixedSize(horizontal: false, vertical: true)
            .tint(theme.text)
    }

    private func attributed(_ span: MarkdownPage.Span) -> AttributedString {
        var text = AttributedString(span.text)
        let isSmall = !span.style.isDisjoint(with: [.lowered, .raised])
        let size = isSmall ? size * 0.7 : size
        let weight = span.style.contains(.bold) ? max(weight, 700) : weight
        text.font =
            span.style.contains(.code)
            ? .system(size: size * 0.9, weight: weight > 600 ? .semibold : .regular, design: .monospaced)
            : Fonts.archivo(size, weight, isSlanted: span.style.contains(.italic))
        if span.style.contains(.raised) { text.baselineOffset = self.size * 0.35 }
        if span.style.contains(.lowered) { text.baselineOffset = self.size * -0.15 }
        if span.style.contains(.code) { text.backgroundColor = theme.raised }
        if span.style.contains(.highlighted) {
            text.backgroundColor = theme.highlight
            text.foregroundColor = theme.text
        }
        if span.style.contains(.struck) { text.strikethroughStyle = .single }
        if let link = span.link.flatMap(URL.init(string:)) {
            text.link = link
            text.underlineStyle = .single
        }
        return text
    }
}
