import Foundation
import ServerSupervision

/// The installed app this program is part of. `scripts/bundle.sh` writes every
/// value, so an app always talks to its own server and database.
struct Installation {
    let name: String
    let serverPort: Int, databasePort: Int
    let composeProject: String
    let program: URL, server: URL, composeFile: URL, backupScript: URL
    let app: URL
    let log: URL
    let backupFolder: URL
    /// What `lifeos undo` would take back at this server. See crates/cli/src/undo.rs.
    let lastChange: URL

    /// nil outside an app made by `scripts/bundle.sh`.
    init?(_ bundle: Bundle) {
        guard let name = bundle.object(forInfoDictionaryKey: "LifeOSName") as? String,
            let serverPort = bundle.object(forInfoDictionaryKey: "LifeOSServerPort") as? Int,
            let databasePort = bundle.object(forInfoDictionaryKey: "LifeOSDatabasePort") as? Int,
            let composeProject = bundle.object(forInfoDictionaryKey: "LifeOSComposeProject") as? String,
            let program = bundle.executableURL,
            let server = bundle.url(forAuxiliaryExecutable: "lifeos-server"),
            let composeFile = bundle.url(forResource: "compose", withExtension: "yaml"),
            let backupScript = bundle.url(forResource: "backup", withExtension: "sh")
        else { return nil }
        (self.name, self.serverPort, self.databasePort) = (name, serverPort, databasePort)
        (self.composeProject, self.program, self.server) = (composeProject, program, server)
        (self.composeFile, self.backupScript) = (composeFile, backupScript)
        // LifeOS.app/Contents/Helpers/LifeOS Server.app
        app = bundle.bundleURL.deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let home = FileManager.default.homeDirectoryForCurrentUser
        log = home.appending(path: "Library/Logs/\(name)/server.log")
        backupFolder = home.appending(path: "Library/Application Support/\(name)/backups")
        // In the folder of LifeOS, whichever the installation.
        lastChange = home.appending(path: "Library/Application Support/LifeOS/undo/127.0.0.1-\(serverPort).json")
    }

    var databaseURL: String { "postgres://lifeos:lifeos@127.0.0.1:\(databasePort)/lifeos" }

    /// The backups in the folder now, newest first.
    func backups() -> [Backup] {
        let files = (try? FileManager.default.contentsOfDirectory(at: backupFolder, includingPropertiesForKeys: nil)) ?? []
        return Backup.all(among: files, calendar: .ofBackups)
    }
}

extension Calendar {
    /// `backup.sh` names its files in this one, whichever the user has chosen for this Mac.
    static var ofBackups: Calendar { Calendar(identifier: .gregorian) }
}
