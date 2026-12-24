use crate::canoa::api::{check, describe, load, parse, retry, save, settle, traced, LoadError, Missing};
use crate::canoa::cn_rt::CnShow;
use std::rc::Rc;

fn shown<T: CnShow>(value: &T) -> String {
    let mut out = String::new();
    value.cn_show(&mut out);
    out
}
fn told(result: &Result<String, LoadError>) -> String {
    match result {
        Ok(value) => value.clone(),
        Err(LoadError::NotFound { missing }) => format!("{}: {}", missing.key, missing.tried.join("+")),
        Err(LoadError::Denied { code }) => format!("code {code}"),
        Err(LoadError::Busy) => "is busy".into(),
    }
}
pub fn calls() -> String {
    let mut out: Vec<String> = Vec::new();
    for key in ["a", "xy", "door", ""] {
        let result = load(key);
        out.push(told(&result));
        if let Err(error) = &result {
            out.push(format!("{}; {}", describe(error), shown(error)));
        }
    }
    out.push([save("k"), save("")].iter().map(|one| one.as_ref().map_or_else(shown, |_| "saved".into())).collect::<Vec<_>>().join(" "));
    out.push([check("abc"), check(""), check("abcd")].iter().map(|one| one.map_or_else(|e| e.raw().into(), |n| n.to_string())).collect::<Vec<_>>().join(" "));
    out.push([parse("7"), parse("x")].iter().map(|one| one.as_ref().map_or_else(|e| e.message.to_string(), |n| n.to_string())).collect::<Vec<_>>().join(" "));
    let made = LoadError::NotFound { missing: Missing { key: "k".into(), tried: vec!["here".into()] } };
    out.extend([describe(&made), settle(&Ok(3)), settle(&Err(made.clone()))]);
    if let Err(mut more) = traced::<i64, LoadError>(&Err(made.clone()), 5) {
        if let LoadError::NotFound { missing } = &mut more.error {
            missing.tried.push("there".into());
        }
        out.push(format!("{} {} {}", more.at, describe(&more.error), describe(&made)));
    }
    out.push(settle(&retry(Rc::new(Ok))));
    let first = made.clone();
    out.push(settle(&retry(Rc::new(move |n| if n == 1 { Err(first.clone()) } else { Ok(n) }))));
    out.push(settle(&retry(Rc::new(|code| Err(LoadError::Denied { code })))));
    out.join("\n")
}
