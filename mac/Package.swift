// swift-tools-version: 6.1
import PackageDescription

let package = Package(
    name: "LifeOSMac",
    platforms: [.macOS(.v15)],
    dependencies: [
        .package(url: "https://github.com/grpc/grpc-swift-2.git", from: "2.4.0"),
        .package(url: "https://github.com/grpc/grpc-swift-nio-transport.git", from: "2.6.0"),
        .package(url: "https://github.com/grpc/grpc-swift-protobuf.git", from: "2.0.0"),
        .package(url: "https://github.com/swiftlang/swift-markdown.git", from: "0.7.3"),
    ],
    targets: [
        // Pure rules. No UI, no network.
        .target(name: "LifeOSDomain"),
        // The gRPC adapter. `lifeos` links to the repository's contract.
        .target(
            name: "LifeOSServer",
            dependencies: [
                "LifeOSDomain",
                .product(name: "GRPCCore", package: "grpc-swift-2"),
                .product(name: "GRPCNIOTransportHTTP2", package: "grpc-swift-nio-transport"),
                .product(name: "GRPCProtobuf", package: "grpc-swift-protobuf"),
            ],
            plugins: [.plugin(name: "GRPCProtobufGenerator", package: "grpc-swift-protobuf")]
        ),
        .target(
            name: "LifeOSUI",
            dependencies: ["LifeOSDomain", .product(name: "Markdown", package: "swift-markdown")],
            resources: [.copy("Resources")]
        ),
        .executableTarget(name: "LifeOS", dependencies: ["LifeOSUI", "LifeOSServer"]),
        // What keeps an installed server running. No processes, no network.
        .target(name: "ServerSupervision"),
        // The menu bar icon that runs the server of an installed app.
        .executableTarget(
            name: "ServerMenu",
            dependencies: [
                "ServerSupervision", "LifeOSServer",
                .product(name: "GRPCCore", package: "grpc-swift-2"),
                .product(name: "GRPCNIOTransportHTTP2", package: "grpc-swift-nio-transport"),
            ]),
        // Seeds a server, and drives the built app from outside.
        .target(name: "AppDriving", dependencies: ["LifeOSServer"]),
        // The end-to-end scenarios.
        .executableTarget(
            name: "AppScenario",
            dependencies: [
                "AppDriving", "LifeOSServer",
                .product(name: "GRPCCore", package: "grpc-swift-2"),
                .product(name: "GRPCNIOTransportHTTP2", package: "grpc-swift-nio-transport"),
            ]),
        // One step at a time in an app that is already running, for scripts/user-test.sh.
        .executableTarget(name: "AppSession", dependencies: ["AppDriving", "LifeOSServer"]),
        .testTarget(name: "LifeOSDomainTests", dependencies: ["LifeOSDomain"]),
        .testTarget(name: "LifeOSUITests", dependencies: ["LifeOSUI"]),
        .testTarget(name: "ServerSupervisionTests", dependencies: ["ServerSupervision"]),
    ]
)
