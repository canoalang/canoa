import Foundation

func modifiedAt(_ path: String) throws -> Int {
    // `attributesOfItem` reads a link itself, so the path is resolved first.
    let file = URL(fileURLWithPath: path).resolvingSymlinksInPath().path
    let attributes = try FileManager.default.attributesOfItem(atPath: file)
    guard let date = attributes[.modificationDate] as? Date else {
        throw CocoaError(.fileReadUnknown)
    }
    return Int(date.timeIntervalSince1970 * 1000)
}
