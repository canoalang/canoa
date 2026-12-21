struct SettingError: Error, CustomStringConvertible {
    let description: String
}

func readSetting(_ key: String) throws -> String {
    if key == "theme" { return "dark" }
    throw SettingError(description: "no such key")
}
