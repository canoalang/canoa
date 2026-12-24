use crate::canoa::api::{both, boxed, count, first, index_of, largest, mapped, text, twice, unboxed, Item, Point, Shape};
use crate::canoa::cn_rt::CnShow;

fn shown<T: CnShow>(value: &T) -> String {
    let mut out = String::new();
    value.cn_show(&mut out);
    out
}
pub fn calls() -> String {
    let mut out: Vec<String> = Vec::new();
    let item = Item { name: "a".into(), tags: vec!["x".into()] };
    let mut pair = twice(&item);
    pair[0].tags.push("y".into());
    let mut head = first(std::slice::from_ref(&item)).unwrap();
    head.name = "b".into();
    out.extend([shown(&item), text(&item, &pair), shown(&head)]);
    out.push(format!("{}", first::<i64>(&[]).is_none()));
    out.push(format!("{} {}", index_of(&[item.clone(), head.clone()], &Item { name: "b".into(), tags: vec!["x".into()] }), index_of(&["p".to_string()], &"q".to_string())));
    let shape = Shape::Named { name: "s".into() };
    out.push(format!("{}", index_of(&[Shape::Empty, shape.clone()], &Shape::Named { name: "s".into() })));
    out.push(text(&shape, &[shape.clone(), Shape::Empty]));
    out.push(count(&["k".to_string(), "l".to_string(), "k".to_string()]).entries().iter().map(|(k, n)| format!("{k}{n}")).collect::<Vec<_>>().join(" "));
    out.push(format!("{} {}", largest(&[3, 9, 4], &0), largest(&["b".to_string(), "a".to_string()], &String::new())));
    out.push(format!("{} {}", largest(&[1.5, f64::NAN, 2.5], &0.5), largest(&[false, true], &false)));
    out.push(format!("{} {}", largest(&[3i64, 9], &4), text(&'a', &['b'])));
    out.push(largest(&[head, item.clone()], &item).name);
    out.push(text(&"s".to_string(), &["t".to_string()]));
    out.push(both(&Point { x: 1, y: 2 }, &5i64, &[(Point { x: 1, y: 2 }, 5), (Point { x: 1, y: 2 }, 4)]));
    out.push(mapped(&[1i64, 2], std::rc::Rc::new(|x: &i64| format!("n{x}"))).join(" "));
    let mut held = boxed(&item, None);
    held.value.tags.push("z".into());
    out.push(format!("{} {}", item.tags.len(), unboxed(&held)));
    out.push(format!("{}", index_of(&[held.clone()], &held)));
    out.join("\n")
}
