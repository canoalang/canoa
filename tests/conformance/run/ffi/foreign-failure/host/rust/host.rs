pub fn read_setting(key: &str) -> Result<String, String> {
    if key == "theme" { Ok("dark".to_string()) } else { Err("no such key".to_string()) }
}
