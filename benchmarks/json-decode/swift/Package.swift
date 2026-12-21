// swift-tools-version: 6.2
import PackageDescription
let package = Package(name: "Bench", products: [.executable(name: "Bench", targets: ["Bench"])], targets: [.executableTarget(name: "Bench")], swiftLanguageModes: [.v6])
