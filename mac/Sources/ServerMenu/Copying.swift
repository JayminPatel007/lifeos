import Foundation
import ServerSupervision

/// `ServerMenu --copy-backups <folder>` copies the backups that the folder lacks, and prints this as JSON.
/// It is a process of its own, because one that waits for a disk that hangs may not even be able to exit.
struct Copying: Codable {
    /// The name of the newest backup that has a copy now. nil when none has, or when the folder is away.
    var newest: String?
    /// Why it could not copy everything
    var problem: String?

    static func run(from newestFirst: [Backup], to folder: URL) -> Copying {
        // Only your user account can read a copy, where the disk knows accounts.
        umask(0o077)
        var result = Copying()
        do {
            var names = try FileManager.default.contentsOfDirectory(atPath: folder.path)
            defer { result.newest = newestFirst.map(\.file.lastPathComponent).first(where: names.contains) }
            for backup in SecondCopy.missing(from: names, of: newestFirst) {
                try copy(backup.file, to: folder)
                names.append(backup.file.lastPathComponent)
            }
        } catch CocoaError.fileReadNoSuchFile {
            result.problem =
                "The folder “\(folder.lastPathComponent)” is not there. Connect its disk, or choose another one"
        } catch { result.problem = error.localizedDescription }
        return result
    }

    /// A copy has its final name only when it is complete. One that was stopped leaves a `.part` file, which the next
    /// try writes over. Nothing in the folder is ever deleted.
    private static func copy(_ file: URL, to folder: URL) throws {
        let part = folder.appending(path: "\(file.lastPathComponent).part")
        try Data(contentsOf: file).write(to: part)
        let written = try FileHandle(forUpdating: part)
        try written.synchronize()
        try written.close()
        // It fails when the name is taken. exFAT has no rename that does.
        try FileManager.default.moveItem(at: part, to: folder.appending(path: file.lastPathComponent))
    }
}

/// The chosen folder is a setting of this program, so it outlasts a new release and a restart of the Mac.
extension SecondCopy {
    private static let folderKey = "SecondCopyFolder", newestKey = "SecondCopyNewest"

    init?(from settings: UserDefaults) {
        guard let folder = settings.string(forKey: Self.folderKey) else { return nil }
        let newest = settings.string(forKey: Self.newestKey).map { URL(fileURLWithPath: $0) }
        self.init(folder: URL(fileURLWithPath: folder), newest: newest.flatMap { Backup(file: $0, calendar: .ofBackups) })
    }

    static func save(_ copy: SecondCopy?, in settings: UserDefaults) {
        settings.set(copy?.folder.path, forKey: folderKey)
        settings.set(copy?.newest?.file.path, forKey: newestKey)
    }
}
