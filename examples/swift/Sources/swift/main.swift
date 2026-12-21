import AppCore
import Foundation

// The server of the contract test: `swift run swift http://127.0.0.1:8080`.
let base = CommandLine.arguments.dropFirst().first ?? "http://127.0.0.1:8080"
FileHandle.standardOutput.write(Data(await contract(base).utf8))
