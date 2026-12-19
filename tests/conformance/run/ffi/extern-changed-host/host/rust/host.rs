pub fn push(xs: &mut Vec<i64>, value: i64) { xs.push(value); }
pub fn bump(n: &mut i64) { *n += 1; }
pub fn take(stock: &mut i64, count: i64) -> bool {
    if *stock < count { return false; }
    *stock -= count;
    true
}
pub fn append(text: &mut String, part: &str) { text.push_str(part); }
pub fn spoil(ids: &mut Vec<i64>) { ids[0] = 9007199254740992; }
