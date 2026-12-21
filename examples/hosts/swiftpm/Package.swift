// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "swiftpm",
    platforms: [.macOS(.v15), .iOS(.v18)],
    products: [.library(name: "Shared", targets: ["Shared"])],
    targets: [
        .target(name: "Shared", exclude: ["canoa"]),
    ],
    swiftLanguageModes: [.v6]
)
