import Foundation
import Markdown

/// A text in Markdown, read into what a page shows. It knows the basic syntax and the extended
/// one of https://www.markdownguide.org/extended-syntax/.
/// swift-markdown reads what GitHub has. `Reader` adds the rest.
struct MarkdownPage: Equatable {
    struct Style: OptionSet, Hashable {
        let rawValue: Int
        static let bold = Style(rawValue: 1), italic = Style(rawValue: 2), code = Style(rawValue: 4)
        static let struck = Style(rawValue: 8), highlighted = Style(rawValue: 16)
        static let lowered = Style(rawValue: 32), raised = Style(rawValue: 64)
    }
    /// Text with one look. A link to a place on the page starts with `#`.
    struct Span: Equatable {
        var text: String
        var style: Style = []
        var link: String?
    }
    enum Marker: Equatable { case bullet, number(Int), task(isDone: Bool) }
    struct Item: Equatable {
        let marker: Marker
        let blocks: [Block]
    }
    struct Definition: Equatable {
        var terms: [[Span]]
        var meanings: [[Span]] = []
    }
    enum Edge: Equatable { case leading, center, trailing }
    struct Table: Equatable {
        let edges: [Edge]
        let header: [[Span]]
        let rows: [[[Span]]]
    }
    indirect enum Block: Equatable {
        case heading(level: Int, [Span])
        case paragraph([Span])
        case code(String)
        case quote([Block])
        case list([Item])
        case definitions([Definition])
        case table(Table)
        case rule
    }

    let blocks: [Block]
    /// The footnotes, in the order of their numbers.
    let notes: [[Block]]
    /// Where each link to a place on the page leads: an index in `blocks`, and after them in `notes`.
    let targets: [String: Int]

    init(_ text: String) {
        var reader = Reader(text)
        (blocks, notes, targets) = reader.read()
    }
}

/// Stands in for a character while swift-markdown reads the text, so that it takes no part in its syntax.
private enum Mark {
    /// One `~` is for subscript here. swift-markdown would strike the text out.
    static let tilde: Unicode.Scalar = "\u{10FFD0}"
    static let caret: Unicode.Scalar = "\u{10FFD1}"
    /// What had a backslash before it, which swift-markdown would drop.
    static let escaped: [Unicode.Scalar: Unicode.Scalar] = [
        "=": "\u{10FFD2}", "^": "\u{10FFD3}", ":": "\u{10FFD4}", "~": "\u{10FFD5}", "[": "\u{10FFD6}",
    ]
    private static let plain: [Unicode.Scalar: String] = [tilde: "~", caret: "^"]
    private static let unescaped = Dictionary(uniqueKeysWithValues: escaped.map { ($1, String($0)) })

    static func hide(_ text: String) -> String {
        let source = Array(text.unicodeScalars)
        var result = String.UnicodeScalarView()
        var i = 0
        while i < source.count {
            let scalar = source[i]
            if scalar == "\\", i + 1 < source.count {
                if let mark = escaped[source[i + 1]] { result.append(mark) } else { result.append(contentsOf: source[i...i + 1]) }
                i += 2
            } else if scalar == "~" {
                let end = source[i...].firstIndex { $0 != "~" } ?? source.count
                if end - i == 1 { result.append(tilde) } else { result.append(contentsOf: source[i..<end]) }
                i = end
            } else {
                result.append(scalar == "^" ? caret : scalar)
                i += 1
            }
        }
        return String(result)
    }

    /// In code a backslash stays.
    static func show(_ text: String, inCode: Bool = false) -> String {
        var result = String.UnicodeScalarView()
        for scalar in text.unicodeScalars {
            if let plain = plain[scalar] {
                result.append(contentsOf: plain.unicodeScalars)
            } else if let character = unescaped[scalar] {
                result.append(contentsOf: ((inCode ? "\\" : "") + character).unicodeScalars)
            } else {
                result.append(scalar)
            }
        }
        return String(result)
    }
}

/// One character of a paragraph on its way to a `Span`.
private struct Glyph {
    var scalar: Unicode.Scalar
    var style: MarkdownPage.Style
    var link: String?
    /// Code and addresses hold no more syntax.
    var isLiteral = false
}

extension String {
    fileprivate init(_ glyphs: some Sequence<Glyph>) {
        var scalars = String.UnicodeScalarView()
        scalars.append(contentsOf: glyphs.lazy.map(\.scalar))
        self.init(scalars)
    }
}

private struct Reader {
    typealias Page = MarkdownPage
    private let body: String
    private let noteTexts: [String: String]
    /// The names of all footnotes, as they were written.
    private let noteNames: [String]
    /// The names of the footnotes that were referred to, in the order of their numbers.
    private var noteOrder: [String] = []
    private var targets: [String: Int] = [:]
    /// The index of the block being read, for `targets`.
    private var place = 0
    /// How many quotes and lists are around what is being read. Deeper ones are shown at the last level.
    private var depth = 0
    private static let deepest = 8

    init(_ text: String) { (body, noteTexts, noteNames) = Self.takingOutNotes(from: text) }

    mutating func read() -> ([Page.Block], [[Page.Block]], [String: Int]) {
        let blocks = blocks(in: body, isPage: true)
        var notes: [[Page.Block]] = []
        // A note can refer to another one, which then gets the next number.
        while true {
            if notes.count == noteOrder.count {
                // One that nothing refers to still shows, so that no text is lost.
                guard let left = noteNames.first(where: { !noteOrder.contains($0) }) else { break }
                noteOrder.append(left)
            }
            place = blocks.count + notes.count
            targets["fn-\(notes.count + 1)"] = place
            notes.append(self.blocks(in: noteTexts[noteOrder[notes.count]]!, isPage: false))
        }
        return (blocks, notes, targets)
    }

    // MARK: Footnotes

    /// `[^name]: text`, with the indented lines after it. In a code block it is only text.
    private static func takingOutNotes(from text: String) -> (body: String, notes: [String: String], names: [String]) {
        var body: [Substring] = [], names: [String] = [], notes: [String: [Substring]] = [:]
        var fence: Substring?, note: String?
        for line in text.split(separator: "\n", omittingEmptySubsequences: false) {
            if let open = fence {
                body.append(line)
                if let close = line.firstMatch(of: /^ {0,3}(`{3,}|~{3,})[ \t]*$/)?.1, close.hasPrefix(open) { fence = nil }
            } else if let name = note, line.allSatisfy(\.isWhitespace) {
                notes[name]!.append("")
            } else if let name = note, let inner = line.firstMatch(of: /^(?: {4}|\t)(.*)$/)?.1 {
                notes[name]!.append(inner)
            } else if let (_, name, first) = line.firstMatch(of: /^ {0,3}\[\^([^\[\]\s]+)\]:[ \t]*(.*)$/)?.output,
                notes[String(name)] == nil
            {
                note = String(name)
                notes[String(name)] = [first]
                names.append(String(name))
                body.append("")
            } else {
                if note != nil { body.append("") }
                note = nil
                fence = line.firstMatch(of: /^ {0,3}(`{3,}(?=[^`]*$)|~{3,})/)?.1
                // swift-markdown runs out of stack on some thousands of quotes in each other.
                body.append(line.replacing(/^(?:[ \t]*>){100,}/, with: String(repeating: ">", count: 100)))
            }
        }
        return (body.joined(separator: "\n"), notes.mapValues { $0.joined(separator: "\n") }, names)
    }

    // MARK: Blocks

    private mutating func blocks(in text: String, isPage: Bool) -> [Page.Block] {
        // Smart options would change the quotes and dashes that were typed.
        let document = Document(parsing: Mark.hide(text), options: [.disableSmartOpts, .disableSourcePosOpts])
        return blocks(in: document, isPage: isPage)
    }

    private mutating func blocks(in parent: some Markup, isPage: Bool = false) -> [Page.Block] {
        depth += 1
        defer { depth -= 1 }
        var result: [Page.Block] = []
        for child in parent.children {
            if isPage { place = result.count }
            switch child {
            case let heading as Markdown.Heading: result.append(self.heading(heading))
            case let paragraph as Paragraph:
                let text = glyphs(in: paragraph)
                let lines = text.split(omittingEmptySubsequences: false) { $0.scalar == "\n" }
                result.append(definitions(in: lines).map(Page.Block.definitions) ?? .paragraph(spans(text)))
            case let code as CodeBlock:
                result.append(.code(Mark.show(code.code, inCode: true).trimmingCharacters(in: .newlines)))
            case let html as HTMLBlock:
                result.append(.paragraph([.init(text: Mark.show(html.rawHTML, inCode: true).trimmingCharacters(in: .newlines))]))
            case is BlockQuote where depth > Self.deepest, is ListItemContainer where depth > Self.deepest:
                result += blocks(in: child)
            case let quote as BlockQuote: result.append(.quote(blocks(in: quote)))
            case let list as UnorderedList: result.append(.list(items(of: list) { _ in .bullet }))
            case let list as OrderedList: result.append(.list(items(of: list) { .number(Int(list.startIndex) + $0) }))
            case let table as Markdown.Table: result.append(.table(self.table(table)))
            case is ThematicBreak: result.append(.rule)
            default: result += blocks(in: child)
            }
        }
        return result
    }

    private mutating func items(of list: some ListItemContainer, marker: (Int) -> Page.Marker) -> [Page.Item] {
        var items: [Page.Item] = []
        for (index, item) in list.listItems.enumerated() {
            let marker = item.checkbox.map { Page.Marker.task(isDone: $0 == .checked) } ?? marker(index)
            items.append(.init(marker: marker, blocks: blocks(in: item)))
        }
        return items
    }

    private mutating func table(_ table: Markdown.Table) -> Page.Table {
        func cells(_ row: some TableCellContainer) -> [[Page.Span]] { row.cells.map { spans(glyphs(in: $0)) } }
        return .init(
            edges: table.columnAlignments.map {
                switch $0 {
                case .center: .center
                case .right: .trailing
                case .left, nil: .leading
                }
            },
            header: cells(table.head), rows: table.body.rows.map { cells($0) })
    }

    /// `## Title {#name}` can be linked to as `#name`, and without a name as `#title`.
    private mutating func heading(_ heading: Markdown.Heading) -> Page.Block {
        var glyphs = glyphs(in: heading)
        var name: String?
        if let match = String(glyphs).firstMatch(of: /[ \t]*\{#([^\s{}]+)\}[ \t]*$/) {
            name = Mark.show(String(match.1))
            glyphs.removeLast(match.0.unicodeScalars.count)
        }
        let spans = spans(glyphs)
        let words = spans.map(\.text).joined().lowercased().replacing(" ", with: "-")
        let slug = name ?? words.filter { $0.isLetter || $0.isNumber || $0 == "-" || $0 == "_" }
        // As on GitHub, a second heading with the same title is `#title-1`.
        var free = slug, count = 0
        while targets[free] != nil {
            count += 1
            free = "\(slug)-\(count)"
        }
        targets[free] = place
        return .heading(level: heading.level, spans)
    }

    /// Terms, and under them lines that start with a colon and a space. `nil` when `lines` are not that.
    private mutating func definitions(in lines: [ArraySlice<Glyph>]) -> [Page.Definition]? {
        func isMeaning(_ line: ArraySlice<Glyph>) -> Bool {
            guard let first = line.first, !first.isLiteral, first.scalar == ":", let next = line.dropFirst().first else { return false }
            return next.scalar == " " || next.scalar == "\t"
        }
        guard lines.count > 1, !isMeaning(lines[0]), lines.contains(where: isMeaning) else { return nil }
        var result: [Page.Definition] = []
        for (index, line) in lines.enumerated() {
            if isMeaning(line) {
                result[result.count - 1].meanings.append(spans(Array(line.dropFirst().drop { $0.scalar == " " || $0.scalar == "\t" })))
            } else if let last = result.last, last.meanings.isEmpty {
                result[result.count - 1].terms.append(spans(Array(line)))
            } else if result.isEmpty || index + 1 < lines.count && isMeaning(lines[index + 1]) {
                result.append(.init(terms: [spans(Array(line))]))
            } else {
                // It goes on with the meaning above it.
                let meaning = result[result.count - 1].meanings.count - 1
                result[result.count - 1].meanings[meaning] += [.init(text: "\n")] + spans(Array(line))
            }
        }
        return result
    }

    // MARK: Text

    private func glyphs(in parent: some Markup) -> [Glyph] {
        var result: [Glyph] = []
        var tags: Page.Style = []
        func add(_ text: String, _ style: Page.Style, _ link: String?, isLiteral: Bool = false) {
            result += text.unicodeScalars.map { Glyph(scalar: $0, style: style.union(tags), link: link, isLiteral: isLiteral) }
        }
        func walk(_ parent: some Markup, _ style: Page.Style, _ link: String?) {
            for child in parent.children {
                switch child {
                case let text as Markdown.Text: add(text.string, style, link, isLiteral: link == text.string)
                // A line break that was typed stays one, as it always did on this page.
                case is SoftBreak, is LineBreak: add("\n", style, link)
                case let code as InlineCode: add(Mark.show(code.code, inCode: true), style.union(.code), link, isLiteral: true)
                case is Strong: walk(child, style.union(.bold), link)
                case is Emphasis: walk(child, style.union(.italic), link)
                case is Strikethrough: walk(child, style.union(.struck), link)
                case let new as Markdown.Link: walk(child, style, Self.address(new.destination) ?? link)
                case let image as Image:
                    // The page loads nothing from the network, so an image is a link to it.
                    let address = Self.address(image.source) ?? link
                    if image.childCount > 0 { walk(child, style, address) } else { add(image.source ?? "", style, address, isLiteral: true) }
                case let html as InlineHTML:
                    switch html.rawHTML.lowercased() {
                    case "<br>", "<br/>", "<br />": add("\n", style, link)
                    case "<mark>": tags.insert(.highlighted)
                    case "</mark>": tags.remove(.highlighted)
                    case "<sub>": tags.insert(.lowered)
                    case "</sub>": tags.remove(.lowered)
                    case "<sup>": tags.insert(.raised)
                    case "</sup>": tags.remove(.raised)
                    default: add(html.rawHTML, style, link, isLiteral: true)
                    }
                default: walk(child, style, link)
                }
            }
        }
        walk(parent, [], nil)
        return result
    }

    /// Only what opens a web page, a mail, or a place on this page.
    private static func address(_ text: String?) -> String? {
        guard let address = text.map({ Mark.show($0) }), let url = URL(string: address) else { return nil }
        let isKnown = address.hasPrefix("#") || ["http", "https", "mailto"].contains(url.scheme?.lowercased())
        return isKnown ? address : nil
    }

    private mutating func spans(_ glyphs: [Glyph]) -> [Page.Span] {
        var glyphs = withLinksNotesAndEmoji(glyphs)
        glyphs = pairing(["=", "="], .highlighted, in: glyphs, acrossSpaces: true)
        glyphs = pairing([Mark.tilde], .lowered, in: glyphs, acrossSpaces: false)
        glyphs = pairing([Mark.caret], .raised, in: glyphs, acrossSpaces: false)
        var spans: [Page.Span] = []
        var rest = glyphs[...]
        while let first = rest.first {
            let run = rest.prefix { $0.style == first.style && $0.link == first.link }
            spans.append(.init(text: Mark.show(String(run)), style: first.style, link: first.link))
            rest = rest.dropFirst(run.count)
        }
        return spans
    }

    private mutating func withLinksNotesAndEmoji(_ glyphs: [Glyph]) -> [Glyph] {
        var result: [Glyph] = []
        var i = 0
        while i < glyphs.count {
            let first = glyphs[i]
            if !first.isLiteral {
                if first.link == nil, let end = Self.endOfAddress(in: glyphs, from: i) {
                    let text = Mark.show(String(glyphs[i..<end]))
                    if let address = Self.address(text.hasPrefix("www.") ? "http://" + text : text) {
                        result += text.unicodeScalars.map { Glyph(scalar: $0, style: first.style, link: address, isLiteral: true) }
                        i = end
                        continue
                    }
                }
                if first.scalar == "[", i + 1 < glyphs.count, glyphs[i + 1].scalar == Mark.caret,
                    let end = glyphs[(i + 2)...].firstIndex(where: { "[] ".unicodeScalars.contains($0.scalar) }), glyphs[end].scalar == "]",
                    let number = number(ofNote: Mark.show(String(glyphs[(i + 2)..<end])))
                {
                    result += "\(number)".unicodeScalars.map {
                        Glyph(scalar: $0, style: first.style.union(.raised), link: "#fn-\(number)", isLiteral: true)
                    }
                    i = end + 1
                    continue
                }
                if first.scalar == ":", let end = glyphs[(i + 1)...].firstIndex(where: { $0.scalar == ":" || $0.scalar == " " }),
                    let emoji = Emoji.named[String(glyphs[(i + 1)..<end])], glyphs[end].scalar == ":"
                {
                    result += emoji.unicodeScalars.map { Glyph(scalar: $0, style: first.style, link: first.link, isLiteral: true) }
                    i = end + 1
                    continue
                }
            }
            result.append(first)
            i += 1
        }
        return result
    }

    /// `nil` when there is no such footnote. The first look at one gives it the next number.
    private mutating func number(ofNote name: String) -> Int? {
        guard noteTexts[name] != nil else { return nil }
        if let index = noteOrder.firstIndex(of: name) { return index + 1 }
        noteOrder.append(name)
        targets["fnref-\(noteOrder.count)"] = place
        return noteOrder.count
    }

    /// Where the web address ends that starts at `start`, without the punctuation of the sentence after it.
    private static func endOfAddress(in glyphs: [Glyph], from start: Int) -> Int? {
        if start > 0, glyphs[start - 1].scalar.properties.isAlphabetic { return nil }
        guard
            let prefix = ["https://", "http://", "www."].first(where: { prefix in
                glyphs[start...].prefix(prefix.count).map(\.scalar) == Array(prefix.unicodeScalars)
            })
        else { return nil }
        var end = glyphs[start...].firstIndex { $0.isLiteral || $0.scalar.properties.isWhitespace || $0.scalar == "<" } ?? glyphs.count
        while end > start {
            let last = glyphs[end - 1].scalar
            let text = glyphs[start..<end].map(\.scalar)
            let closesNothing = last == ")" && text.count { $0 == ")" } > text.count { $0 == "(" }
            guard closesNothing || "?!.,:;*_'\"".unicodeScalars.contains(last) else { break }
            end -= 1
        }
        return end - start > prefix.count ? end : nil
    }

    /// Gives `style` to what stands between two of `mark`, and takes the marks out.
    private func pairing(_ mark: [Unicode.Scalar], _ style: Page.Style, in glyphs: [Glyph], acrossSpaces: Bool) -> [Glyph] {
        func isMark(at i: Int) -> Bool {
            i >= 0 && i + mark.count <= glyphs.count
                && mark.indices.allSatisfy { glyphs[i + $0].scalar == mark[$0] && !glyphs[i + $0].isLiteral }
        }
        func isSpace(_ i: Int) -> Bool { glyphs[i].scalar.properties.isWhitespace }
        /// Three in a row are no mark.
        func isAlone(_ i: Int) -> Bool { !isMark(at: i - 1) && !isMark(at: i + 1) }
        var result: [Glyph] = []
        var i = 0
        // Without a mark that closes, a later one has none either. This keeps a long text fast.
        var canClose = true
        while i < glyphs.count {
            let start = i + mark.count
            if canClose, isMark(at: i), isAlone(i), start < glyphs.count, !isSpace(start) {
                var end = start
                while end < glyphs.count, !(isMark(at: end) && isAlone(end) && !isSpace(end - 1)), acrossSpaces || !isSpace(end) { end += 1 }
                if end > start, isMark(at: end) {
                    result += glyphs[start..<end].map { glyph in
                        var glyph = glyph
                        glyph.style.insert(style)
                        return glyph
                    }
                    i = end + mark.count
                    continue
                }
                canClose = end < glyphs.count
            }
            result.append(glyphs[i])
            i += 1
        }
        return result
    }
}

/// The short names of emoji, as GitHub has them.
private enum Emoji {
    static let named: [String: String] = {
        guard let file = Bundle.module.url(forResource: "Resources/emoji", withExtension: "txt"),
            let lines = try? String(contentsOf: file, encoding: .utf8)
        else { fatalError("emoji.txt is missing from the app") }
        return Dictionary(uniqueKeysWithValues: lines.split(separator: "\n").map { line in
            let end = line.firstIndex(of: " ")!
            return (String(line[..<end]), String(line[line.index(after: end)...]))
        })
    }()
}
