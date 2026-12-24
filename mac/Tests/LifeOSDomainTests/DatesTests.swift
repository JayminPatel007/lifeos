import Foundation
import Testing

@testable import LifeOSDomain

@Test func aDateIsReadAsTheDocsSay() throws {
    let page = URL(filePath: #filePath).appending(path: "../../../../docs/dates.md").standardized
    let rows = try String(contentsOf: page, encoding: .utf8).split(separator: "\n").filter { $0.hasPrefix("| 2") }
    #expect(rows.count > 20)
    for row in rows {
        let cells = row.split(separator: "|").map { $0.trimmingCharacters(in: CharacterSet(charactersIn: " `")) }
        let today = try #require(Day(iso: String(cells[0].prefix(10))))
        #expect((try? Day(written: cells[1], today: today))?.iso == cells[2], "\(row)")
    }
}
