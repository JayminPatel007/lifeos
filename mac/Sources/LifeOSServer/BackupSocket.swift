import Foundation

/// The file on which the menu bar program of an installed LifeOS answers `BackupService`.
public enum BackupSocket {
    /// Every installation has its own, named after the address of its server, as the undo files of `lifeos` are.
    /// `Keeper` in crates/cli/src/backup.rs looks for the same one.
    public static func file(host: String, port: Int) -> URL {
        FileManager.default.homeDirectoryForCurrentUser
            .appending(path: "Library/Application Support/LifeOS/sockets/\(host)-\(port).sock")
    }
}
