use crate::canoa::main::{all, field, Same};
pub fn listed() -> String {
    let fields: Vec<_> = field::all().into_iter().map(|x| x.raw().to_string()).collect();
    let alls: Vec<_> = all::all().into_iter().map(|x| x.raw().to_string()).collect();
    let sames: Vec<_> = Same::all().into_iter().map(|x| x.raw().to_string()).collect();
    format!(
        "{} {} {} {} {} {}",
        fields.join(", "), field::from("a") == Some(field::field), alls.join(", "), all::from(3).is_none(),
        sames.join(", "), Same::from(2) == Some(Same::Same),
    )
}
