//! The part of the runtime that a build unit uses (`targets/typescript.md`, section 12.1, rule 2).

use std::collections::{HashMap, HashSet};

/// A host imports it with no module that names it (CD-ts-36).
const HOST: &str = "cn_isTrap";

/// `text` with the items that `roots` reach, in the order of the file. An item is a declaration at the start of a line
/// with the comments before it, and it reaches every item whose name stands in its text. The exported types always
/// stay: a host may name them, and they are no code.
pub fn used<'a>(text: &'a str, roots: impl Iterator<Item = &'a str>) -> String {
    let items = items(text);
    let by_name: HashMap<&str, usize> = (items.iter().enumerate())
        .map(|(index, item)| (item.name, index))
        .collect();
    let mut keep = HashSet::new();
    let types = (items.iter()).filter(|item| item.is_type && item.code.starts_with("export "));
    let mut open: Vec<usize> = (roots.chain([HOST]).chain(types.map(|item| item.name)))
        .map(|name| by_name[name])
        .collect();
    while let Some(index) = open.pop() {
        if keep.insert(index) {
            open.extend(words(items[index].code).filter_map(|word| by_name.get(word)));
        }
    }
    (items.iter().enumerate())
        .filter(|(index, _)| keep.contains(index))
        .map(|(_, item)| item.text)
        .collect()
}

struct Item<'a> {
    name: &'a str,
    is_type: bool,
    /// The comments before the declaration, and the declaration.
    text: &'a str,
    code: &'a str,
}

fn items(text: &str) -> Vec<Item<'_>> {
    let mut items: Vec<Item> = Vec::new();
    // The start of the comments and of the empty lines since the last declaration.
    let mut lead = 0;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        if let Some((name, is_type)) = head(line) {
            items.push(Item {
                name,
                is_type,
                text: &text[lead..offset],
                code: &text[start..offset],
            });
            lead = offset;
        } else if let Some(item) = items.last_mut()
            && !line.starts_with(['/', '\n'])
            && !line.starts_with(" *")
        {
            // A line of the last declaration, with the empty lines and the comments inside it.
            let from = offset_in(text, item.text);
            let code = offset_in(text, item.code);
            item.text = &text[from..offset];
            item.code = &text[code..offset];
            lead = offset;
        }
    }
    items
}

fn offset_in(text: &str, part: &str) -> usize {
    part.as_ptr() as usize - text.as_ptr() as usize
}

/// The name of the declaration that starts on `line`, and whether it is a type.
fn head(line: &str) -> Option<(&str, bool)> {
    let mut words = line.split([' ', '(', '<', ':', ';', '=']);
    let mut word = words.next()?;
    while matches!(word, "export" | "declare" | "async") {
        word = words.next()?;
    }
    match word {
        "type" | "interface" => Some((words.next()?, true)),
        "const" | "let" | "function" | "class" => Some((words.next()?, false)),
        _ => None,
    }
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$'))
        .filter(|word| !word.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RUNTIME, printer};

    /// A line that no rule of `head` knows would be a part of the declaration before it, and go away with it.
    #[test]
    fn each_line_at_the_margin_starts_a_declaration() {
        for line in RUNTIME.lines() {
            assert!(
                !line.starts_with(|c: char| c.is_ascii_alphabetic()) || head(line).is_some(),
                "{line}"
            );
        }
        assert!(used(RUNTIME, ["cn_errorFrom"].into_iter()).contains("export class CnError {"));
    }

    /// `noUnusedLocals` of a strict project rejects a variable that the kept text only writes, unless it is exported.
    /// The text of several functions is the union of their texts, so the texts of the single functions are enough.
    #[test]
    fn a_part_of_the_runtime_reads_each_private_variable_that_it_holds() {
        for name in printer::runtime_names(u128::MAX) {
            let text = used(RUNTIME, std::iter::once(name));
            let code: String = items(&text).iter().map(|item| item.code).collect();
            for variable in items(&text)
                .iter()
                .filter(|item| item.code.starts_with("let "))
            {
                let read = code.split(variable.name).skip(2).any(|after| {
                    ![" = ", " += ", " -= "]
                        .iter()
                        .any(|write| after.starts_with(write))
                });
                assert!(
                    read,
                    "`{name}` keeps `{}` and does not read it",
                    variable.name
                );
            }
        }
    }
}
