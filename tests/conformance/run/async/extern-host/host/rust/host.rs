pub async fn load_note(id: i64) -> Option<String> {
    tokio::task::yield_now().await;
    if id == 1 { Some("note 1".to_string()) } else { None }
}
pub async fn store_note(text: &str) -> Result<i64, String> {
    tokio::task::yield_now().await;
    if text.is_empty() { Err("empty".to_string()) } else { Ok(text.len() as i64) }
}
