pub async fn load_note(id: i64) -> Option<String> {
    if id == 0 { None } else { Some(format!("note {id}")) }
}
