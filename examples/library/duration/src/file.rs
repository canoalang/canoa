use std::time::UNIX_EPOCH;

pub fn changed_at(path: &str) -> std::io::Result<i64> {
    let time = std::fs::metadata(path)?.modified()?;
    Ok(time
        .duration_since(UNIX_EPOCH)
        .map_or(0, |past| past.as_millis() as i64))
}
