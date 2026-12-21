// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "swift",
    platforms: [.macOS(.v15), .iOS(.v18)],
    products: [.library(name: "AppCore", targets: ["AppCore"])],
    targets: [
        .target(name: "AppCore", exclude: ["canoa"]),
        .executableTarget(name: "swift", dependencies: ["AppCore"]),
        .testTarget(name: "AppCoreTests", dependencies: ["AppCore"]),
    ],
    swiftLanguageModes: [.v6]
)
