import Foundation
import Testing

@testable import LifeOSDomain

/// The cells of each table row in `docs/dates.md` that starts with `prefix`.
private func documented(_ prefix: String) throws -> [[String]] {
    let page = URL(filePath: #filePath).appending(path: "../../../../docs/dates.md").standardized
    return try String(contentsOf: page, encoding: .utf8).split(separator: "\n").filter { $0.hasPrefix(prefix) }.map { row in
        row.split(separator: "|").map { $0.trimmingCharacters(in: CharacterSet(charactersIn: " `")) }
    }
}

@Test func aDateIsReadAsTheDocsSay() throws {
    let rows = try documented("| 2")
    #expect(rows.count > 20)
    for cells in rows {
        let today = try #require(Day(iso: String(cells[0].prefix(10))))
        #expect((try? Day(written: cells[1], today: today))?.iso == cells[2], "\(cells)")
    }
}
@Test func theEndOfATitleIsReadAsTheDocsSay() throws {
    let rows = try documented("| \"")
    #expect(rows.count > 40)
    let thursday = Day(iso: "2027-01-28")!
    for cells in rows {
        let read = WrittenAction(String(cells[0].dropFirst().dropLast()), today: thursday)
        let shown = [read.title, read.day?.iso ?? "none", read.time?.text ?? "none"]
        #expect(shown == [String(cells[1].dropFirst().dropLast()), cells[2], cells[3]], "\(cells)")
    }
}
@Test func wordsThatAreKeptStayInTheTitle() {
    let thursday = Day(iso: "2027-01-28")!
    func read(_ text: String, keeping kept: String) -> [String?] {
        let read = WrittenAction(text, keeping: kept, today: thursday)
        return [read.title, read.day?.iso, read.time?.text]
    }
    #expect(read("Watch it friday", keeping: "Watch it friday") == ["Watch it friday", nil, nil])
    #expect(read("Watch it friday tomorrow", keeping: "Watch it friday") == ["Watch it friday", "2027-01-29", nil])
    #expect(read("Watch it friday", keeping: "Watch it fri") == ["Watch it friday", nil, nil])
    #expect(read("Ask at 12:00 again", keeping: "Ask at 12:00") == ["Ask at 12:00 again", nil, nil])
    // Changed inside, so it is read again.
    #expect(read("Watch that friday", keeping: "Watch it friday") == ["Watch that", "2027-01-29", nil])
}
@Test func aTitleWithoutADayStaysAsTyped() {
    let read = WrittenAction("  Two  spaces ", today: Day(iso: "2027-01-28")!)
    #expect(read.title == "  Two  spaces " && read.day == nil && read.time == nil)
}
@Test func aTimeIsReadAsTheDocsSay() throws {
    let rows = try documented("| `")
    #expect(rows.count > 5)
    for cells in rows { #expect(TimeOfDay(written: cells[0])?.text == cells[1], "\(cells)") }
}
