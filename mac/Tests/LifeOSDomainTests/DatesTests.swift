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
@Test func aTimeIsReadAsTheDocsSay() throws {
    let rows = try documented("| `")
    #expect(rows.count > 5)
    for cells in rows { #expect(TimeOfDay(written: cells[0])?.text == cells[1], "\(cells)") }
}
