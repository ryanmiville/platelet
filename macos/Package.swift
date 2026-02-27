// swift-tools-version: 5.10
import PackageDescription

let package = Package(
    name: "RyMiNotesApp",
    platforms: [
        .macOS(.v14),
    ],
    products: [
        .executable(name: "RyMiNotesApp", targets: ["RyMiNotesApp"]),
    ],
    targets: [
        .executableTarget(
            name: "RyMiNotesApp",
            path: "Sources",
            linkerSettings: [
                .unsafeFlags([
                    "-L../rust-core/target/debug",
                    "-Xlinker", "-rpath",
                    "-Xlinker", "../rust-core/target/debug",
                ]),
                .linkedLibrary("rymi_notes_core"),
            ]
        ),
        .testTarget(
            name: "RyMiNotesAppTests",
            dependencies: ["RyMiNotesApp"],
            path: "Tests",
            resources: [
                .process("Fixtures"),
            ],
            linkerSettings: [
                .unsafeFlags([
                    "-L../rust-core/target/debug",
                    "-Xlinker", "-rpath",
                    "-Xlinker", "../rust-core/target/debug",
                ]),
                .linkedLibrary("rymi_notes_core"),
            ]
        ),
    ]
)
