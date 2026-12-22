import Foundation

/// The installed app this program is part of. `scripts/bundle.sh` writes every
/// value, so an app always talks to its own server and database.
struct Installation {
    let name: String
    let serverPort: Int, databasePort: Int
    let composeProject: String
    let server: URL, composeFile: URL
    let app: URL
    let log: URL

    /// nil outside an app made by `scripts/bundle.sh`.
    init?(_ bundle: Bundle) {
        guard let name = bundle.object(forInfoDictionaryKey: "LifeOSName") as? String,
            let serverPort = bundle.object(forInfoDictionaryKey: "LifeOSServerPort") as? Int,
            let databasePort = bundle.object(forInfoDictionaryKey: "LifeOSDatabasePort") as? Int,
            let composeProject = bundle.object(forInfoDictionaryKey: "LifeOSComposeProject") as? String,
            let server = bundle.url(forAuxiliaryExecutable: "lifeos-server"),
            let composeFile = bundle.url(forResource: "compose", withExtension: "yaml")
        else { return nil }
        (self.name, self.serverPort, self.databasePort) = (name, serverPort, databasePort)
        (self.composeProject, self.server, self.composeFile) = (composeProject, server, composeFile)
        // LifeOS.app/Contents/Helpers/LifeOS Server.app
        app = bundle.bundleURL.deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        log = FileManager.default.homeDirectoryForCurrentUser.appending(path: "Library/Logs/\(name)/server.log")
    }

    var databaseURL: String { "postgres://lifeos:lifeos@127.0.0.1:\(databasePort)/lifeos" }
}
