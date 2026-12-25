import AppKit
import LifeOSUI
import QuartzCore

/// One line of the file that `crates/perf` reads.
private struct Reading: Encodable {
    var part = "app"
    let name: String
    var unit = "ms"
    let samples: [Double]
}

/// Adds how long this app took to start and to open each screen, and the memory it uses after that.
@MainActor func timeScreens(of store: AppStore, in window: NSWindow, to file: URL) async throws {
    func draw() {
        window.contentView?.layoutSubtreeIfNeeded()
        window.displayIfNeeded()
        CATransaction.flush()
    }
    draw()
    var readings = [Reading(name: "Launch", samples: [try secondsSinceStart() * 1000])]
    var times: [String: [Double]] = [:]
    try await store.tour(
        rounds: 5, rest: { try? await Task.sleep(for: .milliseconds(30)) }, draw: draw,
        took: { times[$0, default: []].append($1 / .milliseconds(1)) })
    readings += times.sorted { $0.key < $1.key }.map { Reading(name: $0.key, samples: $0.value) }
    readings.append(Reading(name: "Memory after every screen", unit: "mb", samples: [try footprint() / 1_000_000]))

    let encoder = JSONEncoder()
    let lines = try readings.map { String(decoding: try encoder.encode($0), as: UTF8.self) + "\n" }.joined()
    if !FileManager.default.fileExists(atPath: file.path) { try Data().write(to: file) }
    let handle = try FileHandle(forWritingTo: file)
    try handle.seekToEnd()
    try handle.write(contentsOf: Data(lines.utf8))
    try handle.close()
}

/// Since macOS made the process, so loading the program counts too.
private func secondsSinceStart() throws -> Double {
    var info = kinfo_proc(), size = MemoryLayout<kinfo_proc>.stride
    var name = [CTL_KERN, KERN_PROC, KERN_PROC_PID, getpid()]
    guard sysctl(&name, 4, &info, &size, nil, 0) == 0 else { throw POSIXError(.init(rawValue: errno) ?? .EIO) }
    let start = info.kp_proc.p_starttime
    return Date().timeIntervalSince1970 - Double(start.tv_sec) - Double(start.tv_usec) / 1_000_000
}

/// In bytes, as Activity Monitor counts it.
private func footprint() throws -> Double {
    var usage = rusage_info_v4()
    let result = withUnsafeMutablePointer(to: &usage) {
        $0.withMemoryRebound(to: rusage_info_t?.self, capacity: 1) { proc_pid_rusage(getpid(), RUSAGE_INFO_V4, $0) }
    }
    guard result == 0 else { throw POSIXError(.init(rawValue: errno) ?? .EIO) }
    return Double(usage.ri_phys_footprint)
}
