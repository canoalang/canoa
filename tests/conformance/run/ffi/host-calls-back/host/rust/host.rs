use crate::canoa::main::{add_to, hook, keep_row, list, map_of, set_index, touch, Row};
use crate::canoa::cn_rt::CnMap;
use std::rc::Rc;
pub fn read_rows(_xs: &[Row], n: i64) -> String { format!("{}", touch(n)) }
pub fn change_rows(xs: &mut Vec<Row>, n: i64) -> i64 { xs.push(Row { id: n, tags: vec![] }); xs[0].tags.push("host".into()); touch(n) }
pub fn change_map(m: &mut CnMap<String, Vec<i64>>, n: i64) { m.set("host".into(), vec![n]); touch(n); m.set("host".into(), vec![n, n]); }
pub fn change_num(t: &mut i64, n: i64) -> i64 { let r = touch(n); *t += 100; r }
pub fn change_text(t: &mut String) { touch(1); t.push('!'); }
pub fn each_row(xs: &[Row], f: Rc<dyn Fn(&Row) -> i64>) -> i64 { xs.iter().map(|x| f(x)).sum() }
pub fn boundary() -> String {
    let mut r = Row { id: 10, tags: vec!["r".into()] }; keep_row(&r); r.tags.push("later".into());
    let mut l = list(); l[0].tags.push("mine".into()); l.push(r);
    let mut m = CnMap::new(); m.set("m".to_string(), vec![1]); set_index(&m); m.set("m".to_string(), vec![1, 2]); m.set("n".to_string(), vec![]);
    let mut o = map_of(); o.set("q".to_string(), vec![]);
    hook(Rc::new(|xs: &[i64]| xs.len() as i64 + 1)); hook(Rc::new(|xs: &[i64]| { touch(7); xs[0] }));
    let mut a = vec![1]; let c = add_to(&mut a, 5);
    format!("{} {} {} {} {}", l.len(), o.size(), m.size(), c, a.len())
}
pub fn give(m: &CnMap<String, Vec<i64>>) -> CnMap<String, Vec<i64>> { m.clone() }
