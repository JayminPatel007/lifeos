import AppDriving
import CoreGraphics
import Foundation
import LifeOSDomain
import LifeOSServer

// One step in an app that scripts/user-test.sh started. That script documents the commands.
// AppSession check
// AppSession seed <port> <today> <month|crowded|long>
// AppSession menu <pid> [item]    prints the menu of a menu bar icon, or presses an item in it
// AppSession <pid> <snapshot file> <look|press|fill|type|key|scroll> <arguments>

let keyCodes: [String: CGKeyCode] = [
    "return": 36, "tab": 48, "space": 49, "delete": 51, "escape": 53, "left": 123, "right": 124, "down": 125, "up": 126,
    "a": 0, "c": 8, "v": 9, "x": 7, "z": 6, "l": 37, "n": 45, "1": 18, "2": 19, "3": 20, "4": 21, "f": 3, "k": 40,
    "s": 1, "w": 13, ",": 43, "=": 24, "-": 27, "0": 29,
    "b": 11, "d": 2, "e": 14, "g": 5, "h": 4, "i": 34, "j": 38, "m": 46, "o": 31, "p": 35, "q": 12, "r": 15, "t": 17, "u": 32, "y": 16,
    "5": 23, "6": 22, "7": 26, "8": 28, "9": 25, "[": 33, "]": 30, "/": 44, ".": 47,
]

/// `cmd+shift+l` as a key and its modifiers.
func parse(_ chord: String) throws -> (CGKeyCode, CGEventFlags) {
    var parts = chord.lowercased().split(separator: "+").map(String.init)
    guard let last = parts.popLast(), let code = keyCodes[last] else {
        throw Failure("the driver has no key “\(chord)”. It has: \(keyCodes.keys.sorted().joined(separator: " "))")
    }
    let modifiers: [String: CGEventFlags] = [
        "cmd": .maskCommand, "shift": .maskShift, "option": .maskAlternate, "ctrl": .maskControl,
    ]
    return (
        code,
        try parts.reduce(into: []) { flags, part in
            guard let flag = modifiers[part] else { throw Failure("there is no modifier “\(part)”. Use cmd, shift, option, or ctrl.") }
            flags.insert(flag)
        }
    )
}

extension Array {
    /// Neighbours that agree on `matches`, together.
    func chunked(by matches: (Element) -> Bool) -> [[Element]] {
        reduce(into: []) { groups, next in
            if let last = groups.last?.last, matches(last) == matches(next) { groups[groups.count - 1].append(next) } else { groups.append([next]) }
        }
    }
}

func number(_ text: String?) throws -> Int? {
    guard let text else { return nil }
    guard let number = Int(text), number > 0 else { throw Failure("“\(text)” is not a number. Quote names that have spaces.") }
    return number
}

/// macOS drops a posted key when the process that sent it exits at once.
func letKeysArrive() { Thread.sleep(forTimeInterval: 0.2) }

func run(_ arguments: [String]) async throws {
    switch arguments.first {
    case "check": return try AppDriver.checkAccess()
    case "seed":
        guard arguments.count == 4, let port = Int(arguments[1]), let today = Day(iso: arguments[2]),
            let life = SampleLife(rawValue: arguments[3])
        else { break }
        return try await life.fill(GRPCRepository(host: "127.0.0.1", port: port), today: today)
    case "menu":
        guard arguments.count == 2 || arguments.count == 3, let pid = pid_t(arguments[1]) else { break }
        let icon = try MenuBarIcon(pid: pid)
        if arguments.count == 3 { return try icon.press(arguments[2]) }
        return try icon.items().forEach {
            print(String(repeating: "  ", count: $0.level) + $0.title + ($0.isEnabled ? "" : " (off)"))
        }
    default: break
    }
    guard arguments.count >= 3, let pid = pid_t(arguments[0]) else { throw Failure("usage: see scripts/user-test.sh") }
    let app = try AppDriver(attachedTo: pid, snapshotFile: URL(fileURLWithPath: arguments[1]))
    let rest = Array(arguments.dropFirst(3))
    func argument(_ index: Int, _ what: String) throws -> String {
        guard rest.indices.contains(index) else { throw Failure("\(arguments[2]) needs \(what)") }
        return rest[index]
    }
    func optional(_ index: Int) -> String? { rest.indices.contains(index) ? rest[index] : nil }

    switch arguments[2] {
    case "look":
        try app.snapshot(to: URL(fileURLWithPath: argument(0, "a file")))
        // A calendar has a button for each day, which would bury everything else.
        func isDay(_ line: String) -> Bool { line.hasPrefix("button \"Open ") && line.contains("day, ") }
        let lines = try app.items().filter { $0.isVisible && ($0.isControl || !$0.name.allSatisfy(\.isWhitespace)) }.map(\.line)
        for group in lines.chunked(by: isDay) {
            if group.count > 7, isDay(group[0]) {
                print("\(group.count) buttons, one for each day, from \(group[0].dropFirst(7)) to \(group.last!.dropFirst(7))")
            } else {
                group.forEach { print($0) }
            }
        }
        try app.scrollLines().forEach { print($0) }
    case "press":
        if let note = try app.pressVisible(argument(0, "a name"), number(optional(1))) { print(note) }
    case "fill":
        try app.fillVisible(argument(0, "a field"), number(optional(2)), with: argument(1, "the text"))
    case "type":
        app.typeKeys(try argument(0, "the text"))
        letKeysArrive()
    case "key":
        let (code, flags) = try parse(argument(0, "a key"))
        app.key(code, flags)
        letKeysArrive()
    case "scroll":
        guard let way = try AppDriver.Direction(rawValue: argument(0, "a direction")) else {
            throw Failure("scroll down, up, left, or right")
        }
        try app.scroll(way, area: number(optional(1)))
    default: throw Failure("there is no command “\(arguments[2])”")
    }
}

do { try await run(Array(CommandLine.arguments.dropFirst())) } catch {
    FileHandle.standardError.write(Data("error: \(error)\n".utf8))
    exit(1)
}
