use crate::canoa::cn_rt;

pub fn last<T: Clone>(xs: &[T]) -> Option<T> { xs.last().cloned() }
pub fn larger<T: Clone + cn_rt::CnCompare>(a: &T, b: &T) -> T { if a.cn_cmp(b) < 0 { b.clone() } else { a.clone() } }
pub fn keep<T: Clone + cn_rt::CnShow>(value: &T, log: &mut String) -> T {
    log.push_str("kept ");
    value.cn_show(log);
    value.clone()
}
pub fn pick<A: Clone + PartialEq + cn_rt::CnShow, B: Clone + PartialEq>(a: &A, b: &B, seen: &mut Vec<A>) -> B {
    if !seen.contains(a) {
        seen.push(a.clone());
    }
    b.clone()
}
