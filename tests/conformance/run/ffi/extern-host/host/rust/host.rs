use crate::canoa::main::Point;

pub fn device_name() -> String { "device".to_string() }
pub fn next_of(value: i64) -> i64 { value + 1 }
pub fn share(title: &str, tags: &[String]) -> bool { !title.is_empty() && !tags.is_empty() }
pub fn say(line: &str) { println!("{line}"); }
pub fn find(text: &str, by: i64) -> Option<i64> { if text.is_empty() { None } else { Some(by) } }
pub fn note(text: Option<&str>) -> Option<String> { text.map(|text| format!("{text}.")) }
pub fn shift(point: &Point, by: i64) -> String { format!("{}{}", point.label, point.x + by) }
pub fn half(value: f64) -> f64 { value / 2.0 }
pub fn initial(text: &str) -> char { text.chars().next().unwrap_or(' ') }
pub fn side(first_value: i64) -> i64 { first_value + 1 }
pub fn large() -> i64 { 9_007_199_254_740_992 }
