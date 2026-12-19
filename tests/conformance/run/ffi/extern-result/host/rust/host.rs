pub fn read_setting(key: &str) -> Result<String, String> {
    if key.is_empty() { Err("no such key".to_string()) } else { Ok(format!("<{key}>")) }
}
pub fn read_count(key: &str) -> Result<i64, String> { read_setting(key).map(|text| text.len() as i64 - 2) }
pub fn save(key: &str) -> Result<(), String> { read_setting(key).map(|_| ()) }
pub fn lookup_text(key: &str) -> Result<i64, String> { read_count(key) }
