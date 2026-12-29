use std::cell::Cell;

thread_local! {
    static LAST: Cell<i64> = const { Cell::new(0) };
}

pub fn half_of(value: i64) -> Result<i64, String> {
    if value % 2 == 0 { Ok(value / 2) } else { Err("odd".to_string()) }
}

pub async fn load_note(id: i64) -> Option<String> {
    if id == 0 { None } else { Some(format!("note {id}")) }
}

pub fn add_all(into: &mut Vec<i64>, more: &[i64]) {
    into.extend_from_slice(more);
}

pub fn next_id() -> i64 {
    LAST.set(LAST.get() + 1);
    LAST.get()
}

pub fn twice_here(value: i64) -> i64 {
    value * 2
}
