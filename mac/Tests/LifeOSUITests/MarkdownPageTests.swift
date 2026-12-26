import Foundation
import Testing

@testable import LifeOSUI

private typealias Span = MarkdownPage.Span
private func blocks(_ text: String) -> [MarkdownPage.Block] { MarkdownPage(text).blocks }
private func paragraph(_ text: String, _ style: MarkdownPage.Style = []) -> MarkdownPage.Block { .paragraph([Span(text: text, style: style)]) }

@Test func plainTextKeepsItsLineBreaksAndWhatWasTyped() {
    #expect(blocks("Tell the \"truth\" -- early.\nAnd kindly.\n\nMove.") == [
        paragraph("Tell the \"truth\" -- early.\nAnd kindly."), paragraph("Move."),
    ])
}

@Test func theBasicSyntaxIsRead() {
    #expect(blocks("# One\n\n> Said\n\n1. a\n2. b\n   - c\n\n---") == [
        .heading(level: 1, [Span(text: "One")]),
        .quote([paragraph("Said")]),
        .list([
            .init(marker: .number(1), blocks: [paragraph("a")]),
            .init(marker: .number(2), blocks: [paragraph("b"), .list([.init(marker: .bullet, blocks: [paragraph("c")])])]),
        ]),
        .rule,
    ])
    #expect(blocks("**b** *i* `c`") == [
        .paragraph([
            Span(text: "b", style: .bold), Span(text: " "), Span(text: "i", style: .italic), Span(text: " "), Span(text: "c", style: .code),
        ])
    ])
}

@Test func aTableHasItsEdgesAndTheStylesInItsCells() {
    #expect(blocks("| A | B | C |\n| :--- | :---: | ---: |\n| **x** | a&#124;b | H~2~O |") == [
        .table(
            .init(
                edges: [.leading, .center, .trailing],
                header: [[Span(text: "A")], [Span(text: "B")], [Span(text: "C")]],
                rows: [[
                    [Span(text: "x", style: .bold)], [Span(text: "a|b")],
                    [Span(text: "H"), Span(text: "2", style: .lowered), Span(text: "O")],
                ]]))
    ])
}

@Test(arguments: ["```", "~~~"]) func aFencedCodeBlockIsLeftAsItWasTyped(fence: String) {
    let code = "a ~b~ ^c^ ==d== \\= :joy:\n\n[^1]: no footnote\n# no heading"
    #expect(blocks("\(fence)json\n\(code)\n\(fence)\n\nafter[^1]") == [.code(code), paragraph("after[^1]")])
}

@Test func footnotesAreNumberedAsTheyAreReferredTo() {
    let page = MarkdownPage(
        "One[^big] and two.[^1] Again[^big], and [^none].\n\n[^1]: First.\n[^big]: Long.\n\n    More of it.\n\n[^left]: Unused.\n\nLast.")
    #expect(page.blocks == [
        .paragraph([
            Span(text: "One"), Span(text: "1", style: .raised, link: "#fn-1"), Span(text: " and two."),
            Span(text: "2", style: .raised, link: "#fn-2"), Span(text: " Again"), Span(text: "1", style: .raised, link: "#fn-1"),
            Span(text: ", and [^none]."),
        ]),
        paragraph("Last."),
    ])
    #expect(page.notes == [[paragraph("Long."), paragraph("More of it.")], [paragraph("First.")], [paragraph("Unused.")]])
    #expect(page.targets == ["fnref-1": 0, "fnref-2": 0, "fn-1": 2, "fn-2": 3, "fn-3": 4])
}

@Test func aFootnoteCanReferToItselfAndToAnotherOne() {
    let page = MarkdownPage("a[^a]\n\n[^a]: see [^a] and [^b]\n[^b]: end")
    #expect(page.notes.count == 2)
    #expect(page.notes[1] == [paragraph("end")])
}

@Test func headingsCanBeLinkedTo() {
    let page = MarkdownPage("[go](#custom-id)\n\n### My Great Heading {#custom-id}\n\n## Health first!\n\n## Health first!")
    #expect(page.blocks[0] == .paragraph([Span(text: "go", link: "#custom-id")]))
    #expect(page.blocks[1] == .heading(level: 3, [Span(text: "My Great Heading")]))
    #expect(page.targets == ["custom-id": 1, "health-first": 2, "health-first-1": 3])
}

@Test func definitionListsHaveTermsAndMeanings() {
    #expect(blocks("First\n: one\n\nSecond\n: two\n: ==three==") == [
        .definitions([.init(terms: [[Span(text: "First")]], meanings: [[Span(text: "one")]])]),
        .definitions([
            .init(terms: [[Span(text: "Second")]], meanings: [[Span(text: "two")], [Span(text: "three", style: .highlighted)]])
        ]),
    ])
    #expect(blocks("A\n: one\ngoes on\nB\n: two") == [
        .definitions([
            .init(terms: [[Span(text: "A")]], meanings: [[Span(text: "one"), Span(text: "\n"), Span(text: "goes on")]]),
            .init(terms: [[Span(text: "B")]], meanings: [[Span(text: "two")]]),
        ])
    ])
}

@Test func taskListsSayWhatIsDone() {
    #expect(blocks("- [x] Write\n- [ ] Send") == [
        .list([
            .init(marker: .task(isDone: true), blocks: [paragraph("Write")]),
            .init(marker: .task(isDone: false), blocks: [paragraph("Send")]),
        ])
    ])
}

@Test(arguments: [
    ("~~gone~~", "gone", MarkdownPage.Style.struck), ("==very *important*==", nil, .highlighted), ("~2~", "2", .lowered),
    ("^nd^", "nd", .raised), ("<mark>very</mark>", "very", .highlighted), ("<sub>2</sub>", "2", .lowered), ("<sup>2</sup>", "2", .raised),
    ("**==both==**", "both", [.bold, .highlighted]),
] as [(String, String?, MarkdownPage.Style)])
func textIsStyled(source: String, text: String?, style: MarkdownPage.Style) {
    guard let text else {
        #expect(blocks(source) == [.paragraph([Span(text: "very ", style: style), Span(text: "important", style: [style, .italic])])])
        return
    }
    #expect(blocks(source) == [paragraph(text, style)])
}

@Test(arguments: [
    "~5 minutes or ~6 km", "a == b and c == d", "2^3 and 4^5", "at 10:30:45", ":no_such_emoji:", "=====a", "one ==open", "a ~ b", "wwww.", "https://",
])
func whatOnlyLooksLikeSyntaxStaysAsItIs(text: String) {
    #expect(blocks(text) == [paragraph(text)])
}

@Test func aBackslashTakesTheMeaningAway() {
    #expect(blocks("\\==a== \\^b^ \\~c~ \\:joy: \\[^1]\n\n[^1]: x")[0] == paragraph("==a== ^b^ ~c~ :joy: [^1]"))
    #expect(blocks("`\\= ~a~ ^b^`") == [paragraph("\\= ~a~ ^b^", .code)])
}

@Test func emojiHaveShortNames() {
    #expect(blocks("Gone :tent: and :+1:, 🎉") == [paragraph("Gone ⛺ and 👍, 🎉")])
}

@Test func webAddressesAreLinks() {
    let address = "https://a.com/~me/x_y_z?a==b&c=:joy:&d"
    #expect(blocks("See \(address).") == [.paragraph([Span(text: "See "), Span(text: address, link: address), Span(text: ".")])])
    #expect(blocks("(www.a.com)") == [.paragraph([Span(text: "("), Span(text: "www.a.com", link: "http://www.a.com"), Span(text: ")")])])
    #expect(blocks("`http://a.com`") == [paragraph("http://a.com", .code)])
    #expect(blocks("[mine](https://a.com/~me/)") == [.paragraph([Span(text: "mine", link: "https://a.com/~me/")])])
}

@Test func onlyTheWebMailAndThisPageCanBeOpened() {
    #expect(blocks("[x](file:///etc/hosts) [y](javascript:a)") == [paragraph("x y")])
    #expect(blocks("![A tree](https://a.com/t.png)") == [.paragraph([Span(text: "A tree", link: "https://a.com/t.png")])])
}

@Test func theLongestPageOfSyntaxIsReadAtOnce() {
    for piece in ["==a ", "~a", "^a", "[^", ":a", "https://", "**a ", "> ", ">", "- "] {
        let time = ContinuousClock().measure { _ = MarkdownPage(String(repeating: piece, count: 20_000 / piece.count)) }
        #expect(time < .seconds(5), "\(piece) took \(time)")
    }
}

@Test(arguments: ["> ", "- "]) func whatIsNestedTooDeepShowsAtTheLastLevel(marker: String) {
    var inner = blocks(String(repeating: marker, count: 50) + "deep")
    var levels = 0
    while true {
        if case .quote(let blocks) = inner.first { inner = blocks } else if case .list(let items) = inner.first { inner = items[0].blocks } else { break }
        levels += 1
    }
    #expect(inner == [paragraph("deep")])
    #expect(levels == 8)
}
