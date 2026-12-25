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
        #expect((try? Day(written: cells[1], today: today))?.iso == (cells[2] == "no date" ? nil : cells[2]), "\(cells)")
    }
}
@Test func aDayToOpenIsReadAsTheDocsSay() throws {
    let rows = try documented("| **")
    #expect(rows.count > 15)
    for cells in rows {
        let typed = String(cells[0].dropFirst(2).dropLast(2))
        let days = try Day.toOpen(written: typed, today: Day(iso: "2027-01-28")!).map(\.iso)
        #expect(days == cells.dropFirst().filter { !$0.isEmpty }, "\(cells)")
    }
}
@Test func aDayToOpenThatIsNoneSaysWhy() {
    let thursday = Day(iso: "2027-01-28")!
    for (text, reason) in [
        ("31 feb", "February has no 31st."), ("29 feb 2027", "February 2027 has no 29th."), ("", "Not a date. Try 1 May."),
        ("last", "Not a date. Try 1 May."), ("last July", "Not a date. Try 1 May."), ("0 July", "Not a date. Try 1 May."),
    ] {
        do throws(Day.Unreadable) {
            _ = try Day.toOpen(written: text, today: thursday)
            Issue.record("“\(text)” was read")
        } catch { #expect(error.reason == reason, "\(text)") }
    }
}
@Test func theEndOfATitleIsReadAsTheDocsSay() throws {
    // Those of a Routine have three cells.
    let rows = try documented("| \"").filter { $0.count > 3 }
    #expect(rows.count > 40)
    let thursday = Day(iso: "2027-01-28")!
    for cells in rows {
        let read = WrittenAction(String(cells[0].dropFirst().dropLast()), today: thursday)
        let shown = [read.title, read.day?.iso ?? "none", read.time?.text ?? "none", read.deadline?.iso ?? "none"]
        let deadline = cells.count > 4 ? cells[4] : "none"
        #expect(shown == [String(cells[1].dropFirst().dropLast()), cells[2], cells[3], deadline], "\(cells)")
    }
}
@Test func aTitleThatRepeatsIsReadAsTheDocsSay() throws {
    let rows = try documented("| \"").filter { $0.count == 3 }
    #expect(rows.count > 40)
    for cells in rows {
        let typed = String(cells[0].dropFirst().dropLast()), read = WrittenAction(typed, today: Day(iso: "2027-01-28")!)
        let shown = [read.routine.map { "\"\($0.title)\"" } ?? "none", read.routine?.days.summary ?? "none"]
        #expect(shown == Array(cells.dropFirst()), "\(cells)")
        // Return adds it with its days in the title.
        if read.routine != nil {
            #expect(read.day == nil && read.deadline == nil && (read.time != nil || read.title == typed), "\(cells)")
        }
    }
}
@Test func wordsThatAreKeptAskForNoRoutine() {
    let read = WrittenAction("Listen to every day", keeping: "Listen to every day", today: Day(iso: "2027-01-28")!)
    #expect(read.routine == nil && read.title == "Listen to every day")
}
@Test func wordsThatAreKeptStayInTheTitle() {
    let thursday = Day(iso: "2027-01-28")!
    func read(_ text: String, keeping kept: String) -> [String?] {
        let read = WrittenAction(text, keeping: kept, today: thursday)
        return [read.title, read.day?.iso, read.time?.text] + (read.deadline.map { [$0.iso] } ?? [])
    }
    #expect(read("Send it friday by monday", keeping: "Send it friday by monday") == ["Send it friday by monday", nil, nil])
    #expect(read("Send it friday by monday", keeping: "Send it friday") == ["Send it friday", nil, nil, "2027-02-01"])
    #expect(read("Send it by monday", keeping: "Send it by") == ["Send it by monday", nil, nil])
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
