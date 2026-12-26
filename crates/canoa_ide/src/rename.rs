//! References and rename: lookups in the name index (editors and LSP, section 3.10).
use super::*;
use crate::names::{Entry, Name, at, family, joined, names};
use canoa_base::{Encoding, LineIndex, Severity};
use canoa_check::{ItemKind, RawText};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reference {
    pub file: FileId,
    pub span: Span,
    pub declaration: bool,
}

type Files = Vec<(FileId, Vec<Entry>)>;

fn all_names(snapshot: &Snapshot, built: &Built) -> Files {
    (built.files.iter())
        .map(|result| (result.file, names(snapshot, built, result)))
        .collect()
}
fn entries_of(files: &Files, file: FileId) -> &[Entry] {
    (files.iter().find(|(id, _)| *id == file)).map_or(&[], |(_, entries)| entries)
}

/// Every occurrence of the name at `offset` in the build unit, in the order of the paths and the places. A
/// shorthand `{ a }` names a field and a value, so it gives the references of both.
pub fn references(
    snapshot: &Snapshot,
    built: &Built,
    file: &FileResult,
    offset: u32,
) -> Vec<Reference> {
    let files = all_names(snapshot, built);
    let here = entries_of(&files, file.file);
    let wanted: Vec<_> = (at(here, offset).iter())
        .filter_map(|entry| entry.name.as_ref())
        .filter(|name| **name != Name::ForeignMember)
        .flat_map(|name| family(name, &files))
        .collect();
    if wanted.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<Reference> = Vec::new();
    for (file, entries) in &files {
        for entry in entries {
            if !entry
                .name
                .as_ref()
                .is_some_and(|name| wanted.contains(name))
            {
                continue;
            }
            let declaration = entry.role == Role::Decl;
            match found.last_mut() {
                // The two occurrences of one shorthand are one place.
                Some(last) if (last.file, last.span) == (*file, entry.span) => {
                    last.declaration |= declaration;
                }
                _ => found.push(Reference {
                    file: *file,
                    span: entry.span,
                    declaration,
                }),
            }
        }
    }
    found.sort_by_key(|found| (snapshot.path(found.file), found.span.start));
    found
}

/// A place in the messages of a rename.
fn place(snapshot: &Snapshot, file: FileId, span: Span) -> String {
    let text = snapshot.text(file);
    let at = LineIndex::new(&text).line_col(&text, span.start, Encoding::Utf8);
    format!("`{}:{}`", snapshot.path(file), at.line + 1)
}

/// The name that a rename changes.
struct Subject {
    name: Name,
    text: String,
    span: Span,
    /// The name is an alias of an import: it changes in this file only.
    alias: bool,
}

/// The name at `offset` when a rename can change it. The error says why it cannot.
fn subject(
    snapshot: &Snapshot,
    built: &Built,
    file: &FileResult,
    here: &[Entry],
    offset: u32,
) -> Result<Option<Subject>, String> {
    let sigs = &built.signatures;
    // In a shorthand, the name is that of the value: the field has its own declaration to rename.
    let entries = at(here, offset);
    let Some(entry) = (entries.iter().rev())
        .find(|entry| entry.name.is_some())
        .or(entries.last())
    else {
        return Ok(None);
    };
    let written = |span: Span| &file.hir.text[span.start as usize..span.end as usize];
    let text = written(entry.span).to_owned();
    let Some(name) = entry.name.clone() else {
        return Err(format!(
            "`{text}` has no meaning here. Fix the error first."
        ));
    };
    let standard = || Err(format!("`{text}` belongs to Canoa and cannot be renamed."));
    let alias = match &name {
        Name::Primitive(_) | Name::EnumMember(..) => return standard(),
        Name::ForeignMember if text.starts_with('"') => {
            return Err(format!("{text} is a text, and no variant has this name."));
        }
        Name::ForeignMember => {
            return Err(format!(
                "`{text}` belongs to a foreign module and cannot be renamed here."
            ));
        }
        Name::Def(def) => {
            let joined = joined(sigs);
            let others = joined.iter().filter(|(_, one)| *one == def);
            let defs: Vec<_> = (std::iter::once(def).chain(others.map(|(other, _)| other)))
                .filter_map(|def| Some((def, sigs.defs.get(def)?)))
                .collect();
            if defs.is_empty() {
                return Err("The declaration has an error.".into());
            }
            let alias = defs.iter().all(|(_, sig)| *sig.name != *text)
                && here.iter().any(|entry| {
                    entry.role == Role::ImportAlias
                        && entry.name.as_ref() == Some(&name)
                        && written(entry.span) == text
                });
            for (def, sig) in defs.iter().filter(|_| !alias) {
                if def.file.is_declaration() {
                    return standard();
                }
                if text == "main" && sigs.entry == Some(def.file) && sig.owner.is_none() {
                    return Err("`main` is where the program starts and cannot be renamed.".into());
                }
                if let DefKind::Fn {
                    native: Some(inline),
                    ..
                } = &sig.kind
                    && *sig.name == *text
                    && (snapshot.project().targets.iter())
                        .any(|target| !inline.contains(&target.target))
                {
                    return Err(format!(
                        "`{text}` is also the name of the native function that it declares, so it cannot be renamed here."
                    ));
                }
            }
            alias
        }
        Name::Field(def, _) | Name::Payload(def, ..) | Name::Variant(def, _)
            if def.file.is_declaration() =>
        {
            return standard();
        }
        Name::Foreign(spec, _) => {
            let imported = |entry: &Entry| {
                entry.role == Role::ImportName
                    && entry.name.as_ref() == Some(&name)
                    && written(entry.span) == text
            };
            if here.iter().any(imported) {
                return Err(format!(
                    "`{text}` is a name of `{spec}`. Give it a local name with `{text} as other`, then rename that."
                ));
            }
            true
        }
        Name::Module(_) => true,
        _ => false,
    };
    Ok(Some(Subject {
        name,
        text,
        span: entry.span,
        alias,
    }))
}

/// The range and the text of the name at `offset`; `None` when no name is there.
pub fn prepare_rename(
    snapshot: &Snapshot,
    built: &Built,
    file: &FileResult,
    offset: u32,
) -> Result<Option<(Span, String)>, String> {
    let here = names(snapshot, built, file);
    let subject = subject(snapshot, built, file, &here, offset)?;
    Ok(subject.map(|subject| (subject.span, subject.text)))
}

/// The target text that can name `name`: the inline text of its own `extern fn` for a parameter, all target text
/// for a name of the module or a member, none for any other name.
fn raw_texts<'a>(built: &'a Built, name: &Name) -> Vec<(&'a FileResult, &'a RawText)> {
    let inline = |file: FileId, wanted: &dyn Fn(ItemId, &ItemKind) -> bool| {
        let result = built.files.iter().find(|result| result.file == file);
        (result.into_iter())
            .flat_map(|result| result.hir.items.iter().map(move |item| (result, item)))
            .filter(|(_, (id, item))| wanted(*id, &item.kind))
            .filter_map(|(result, (_, item))| match &item.kind {
                ItemKind::Fn { sig, .. } => Some((result, sig.native.as_deref()?)),
                _ => None,
            })
            .flat_map(|(result, texts)| texts.iter().map(move |raw| (result, raw)))
            .collect()
    };
    let of_type = match name {
        Name::Local(file, body, _) => {
            return inline(
                *file,
                &|_, kind| matches!(kind, ItemKind::Fn { body: id, .. } if id == body),
            );
        }
        Name::TypeParam(def, _) => {
            let result = built.files.iter().find(|result| result.file == def.file);
            let item = result.and_then(|result| Src::of(result).item(def.decl));
            return inline(def.file, &|id, _| Some(id) == item);
        }
        Name::Def(def) => Some(*def),
        Name::Field(..) | Name::Payload(..) | Name::Variant(..) | Name::Shape(..) => None,
        _ => return Vec::new(),
    };
    let mut found = Vec::new();
    for result in &built.files {
        found.extend(result.hir.raw.iter().map(|raw| (result, raw)));
        for (_, item) in result.hir.items.iter() {
            found.extend(item.attrs.iter().map(|raw| (result, raw)));
            let texts = match &item.kind {
                ItemKind::Fn { sig, .. } => sig.native.as_deref().unwrap_or_default(),
                // The text of an `extern type` names the native type, not the type itself.
                ItemKind::ExternType { entries }
                    if of_type.is_none_or(|def| {
                        def.file != result.file || Some(def.decl) != item.decl
                    }) =>
                {
                    entries
                }
                _ => &[],
            };
            found.extend(texts.iter().map(|raw| (result, raw)));
        }
    }
    found
}

/// Whether target text names `name`, also in the spelling of another target (MOD5): `userName`, `user_name`.
fn raw_names(raw: &str, name: &str) -> bool {
    let plain = |word: &str| word.replace('_', "").to_lowercase();
    let name = plain(name);
    raw.split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$')))
        .any(|word| !word.is_empty() && plain(word) == name)
}

/// Whether `name` is one word that can be a name; `member`: after a dot, where a keyword can be a name too.
fn valid(name: &str, member: bool) -> bool {
    let (tokens, errors) = canoa_syntax::lex(name);
    errors.is_empty()
        && (0..tokens.len()).all(|token| tokens.span(token).len() == name.len() as u32)
        && tokens.len() == 1
        && (tokens.kind(0) == K::Ident || member && is_word(tokens.kind(0)))
}

/// The edits that give the name at `offset` the text `new` in every file of the build unit, in the order of the
/// paths and the places. The caller applies them to a copy and asks `same_meaning`. `dependencies`: the edits can
/// change the files of the packages that this one uses.
pub fn rename(
    snapshot: &Snapshot,
    built: &Built,
    file: &FileResult,
    offset: u32,
    new: &str,
    dependencies: bool,
) -> Result<Vec<TextEdit>, String> {
    let files = all_names(snapshot, built);
    let Some(Subject {
        name, text, alias, ..
    }) = subject(snapshot, built, file, entries_of(&files, file.file), offset)?
    else {
        return Err("No name is here.".into());
    };
    if new == text {
        return Ok(Vec::new());
    }
    let member = match &name {
        Name::Field(..) | Name::Payload(..) | Name::Variant(..) | Name::Shape(..) => true,
        Name::Def(def) => built.signatures.defs[def].owner.is_some(),
        _ => false,
    };
    if !valid(new, member) {
        return Err(format!("`{new}` is not a name."));
    }
    if !alias {
        for (result, raw) in raw_texts(built, &name) {
            if let Some(word) = [&*text, new]
                .into_iter()
                .find(|word| raw_names(&raw.text, word))
            {
                return Err(format!(
                    "The target text at {} names `{word}`, and a rename does not change target text.",
                    place(snapshot, result.file, raw.span)
                ));
            }
        }
    }
    let wanted = family(&name, &files);
    let mut edits = Vec::new();
    for (result, (_, entries)) in built.files.iter().zip(&files) {
        if alias && result.file != file.file {
            continue;
        }
        let written = |span: Span| &result.hir.text[span.start as usize..span.end as usize];
        // An error can hide a use of the name, which would then keep the old text.
        let unknown = |span: Span| {
            Err(format!(
                "`{text}` at {} has no meaning because of an error. Fix the error first.",
                place(snapshot, result.file, span)
            ))
        };
        if let Some(entry) = (entries.iter()).find(|e| e.name.is_none() && written(e.span) == text)
        {
            return unknown(entry.span);
        }
        if !result.hir.syntax_errors.is_empty() {
            let tokens = &result.parse.tokens;
            let lost = (0..tokens.len())
                .filter(|token| is_word(tokens.kind(*token)))
                .map(|token| tokens.span(token))
                .find(|span| {
                    written(*span) == text
                        && entries.binary_search_by_key(span, |e| e.span).is_err()
                });
            if let Some(span) = lost {
                return unknown(span);
            }
        }
        for (index, entry) in entries.iter().enumerate() {
            if !entry
                .name
                .as_ref()
                .is_some_and(|name| wanted.contains(name))
                || written(entry.span) != text
            {
                continue;
            }
            // `{ a }` keeps the name that does not change: `{ b: a }` for the field, `{ a: b }` for the value.
            let twin = |other: usize| {
                let other = entries.get(other)?;
                (other.span == entry.span && other.name != entry.name).then_some(())
            };
            let value = if twin(index + 1).is_some() {
                format!("{new}: {text}")
            } else if index > 0 && twin(index - 1).is_some() {
                format!("{text}: {new}")
            } else {
                new.to_owned()
            };
            edits.push(TextEdit {
                file: result.file,
                span: entry.span,
                text: value,
            });
        }
        if !dependencies
            && edits.last().is_some_and(|edit| edit.file == result.file)
            && snapshot.package_index(result.file) != Some(0)
        {
            return Err(format!(
                "`{text}` belongs to another package, in `{}`. Rename it in that package.",
                snapshot.path(result.file)
            ));
        }
    }
    edits.sort_by_key(|edit| (snapshot.path(edit.file), edit.span.start));
    Ok(edits)
}

/// Whether a program means the same after the edits of a rename: no new error, and each name has the meaning that
/// it had (TEST2). The two builds are of one workspace, so an id is the same thing in both.
pub fn same_meaning(
    (snapshot, before): (&Snapshot, &Built),
    (new_snapshot, after): (&Snapshot, &Built),
) -> Result<(), String> {
    let errors = |built: &Built| -> Vec<(FileId, Diagnostic)> {
        (built.diagnostics.iter())
            .filter(|(_, diagnostic)| diagnostic.severity == Severity::Error)
            .cloned()
            .collect()
    };
    let mut known: Vec<_> = (errors(before).into_iter())
        .map(|(file, diagnostic)| (file, diagnostic.code))
        .collect();
    for (file, error) in errors(after) {
        match known.iter().position(|known| *known == (file, error.code)) {
            Some(index) => drop(known.swap_remove(index)),
            None => {
                let place = place(new_snapshot, file, error.span);
                return Err(format!(
                    "The rename makes an error at {place}: {}",
                    error.message
                ));
            }
        }
    }
    for (old, new) in before.files.iter().zip(&after.files) {
        let old_names = names(snapshot, before, old);
        let new_names = names(new_snapshot, after, new);
        // An equal place in an inline record type is an equal field: the types hold the names of their fields.
        let same = |old: &Entry, new: &Entry| {
            old.role == new.role
                && match (&old.name, &new.name) {
                    (Some(Name::Shape(_, old)), Some(Name::Shape(_, new))) => old == new,
                    (old, new) => old == new,
                }
        };
        if let Some((_, entry)) = (old_names.iter().zip(&new_names)).find(|(a, b)| !same(a, b)) {
            return Err(format!(
                "`{}` at {} would get another meaning.",
                &new.hir.text[entry.span.start as usize..entry.span.end as usize],
                place(new_snapshot, new.file, entry.span)
            ));
        }
        if old_names.len() != new_names.len() {
            return Err(format!(
                "The names of `{}` would get another meaning.",
                new_snapshot.path(new.file)
            ));
        }
    }
    if before.files.len() != after.files.len() || before.signatures.entry != after.signatures.entry
    {
        return Err("The program would start in another way.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::tests::{check, corpus};
    use canoa_project::Workspace;

    /// The workspace after the edits of a rename.
    fn apply(workspace: &Workspace, snapshot: &Snapshot, edits: &[TextEdit]) -> Workspace {
        let mut fork = workspace.fork();
        for file in snapshot.source_files() {
            let mut text = snapshot.text(*file).to_string();
            for edit in edits.iter().rev().filter(|edit| edit.file == *file) {
                text.replace_range(edit.span.start as usize..edit.span.end as usize, &edit.text);
            }
            fork.set_text(snapshot.path(*file), text.into());
        }
        fork
    }

    /// The rename test of TEST2: in the programs of the conformance suite, a rename to a fresh name is refused or
    /// keeps the meaning of every name.
    #[test]
    fn a_rename_keeps_the_meaning_of_a_program() {
        let mut renamed = BTreeMap::new();
        for (index, (program, mut workspace)) in corpus().into_iter().enumerate() {
            if index % 3 != 0 {
                continue;
            }
            let (snapshot, built) = check(&mut workspace);
            let failed = |built: &Built| {
                (built.diagnostics.iter()).any(|(_, d)| d.severity == Severity::Error)
            };
            if failed(&built) {
                continue;
            }
            let file = &built.files[index % built.files.len()];
            let entries = names(&snapshot, &built, file);
            // The names of Canoa are refused, so one of the first others stands for the program.
            let candidates = (entries.iter().cycle())
                .skip(index * 7 % entries.len())
                .take(entries.len());
            for entry in candidates {
                let new = if (file.hir.text[entry.span.start as usize..])
                    .starts_with(char::is_uppercase)
                {
                    "FreshName"
                } else {
                    "freshName"
                };
                let offset = entry.span.start;
                let Ok(edits) = rename(&snapshot, &built, file, offset, new, false) else {
                    continue;
                };
                let (after, checked) = check(&mut apply(&workspace, &snapshot, &edits));
                let same = same_meaning((&snapshot, &built), (&after, &checked));
                assert_eq!(same, Ok(()), "{program}: {entry:?}");
                let kind = format!("{:?}", entry.name.as_ref().unwrap());
                let kind = kind.split('(').next().unwrap().to_owned();
                *renamed.entry(kind).or_insert(0) += 1;
                break;
            }
        }
        assert!(renamed.values().sum::<usize>() > 150, "{renamed:?}");
        assert!(renamed.len() >= 4, "{renamed:?}");
    }

    const MAIN: &str = r#"import { area, Shape as Form, limit, Point } from "./shapes"
import * as shapes from "./shapes"
import * as path from "ts:node:path"
type Pair<T> = { first: T, second: T }
impl Pair<T> { fn swap(self): Pair<T> { return { first: self.second, second: self.first } } }
const [low, high]: [int, int] = [1, 2]
let total = 0
fn pick<T>(value: T, &count: int): T { count += 1; return value }
fn wrap<T>(value: T): { item: T, note: string } { return { item: value, note: "n" } }
export fn main() {
  let count = 0
  const x = 3
  const point: Point = { x, y: 4 }
  const { x: across, y } = point
  const pair: Pair<int> = { first: low, second: high }
  const { first, second } = pair.swap()
  const form: Form = .Circle(point)
  match (form) {
    .Circle(center) => print(center.x),
    .Dot => print("dot"),
  }
  outer: for (const n of [1, 2]) {
    if (n == 2) { break outer }
    total += n
  }
  const boxed = wrap(1)
  print(boxed.item + pick(x, &count) + across + y + first + second)
  print(area(form) + limit + shapes.limit + total)
  if (form is .Dot) { print(count) }
  #if (ts) { const base: string = path.basename("a/b"); print(base) }
}
"#;
    const SHAPES: &str = r#"export type Point = { x: int, y: int }
export enum Shape { Dot, Circle(center: Point) }
export const limit = 10
export fn area(shape: Shape): int {
  match (shape) {
    .Dot => { return 0 }
    .Circle({ x, y }) => { return x * y }
  }
}
"#;

    fn project(files: &[(&str, &str)]) -> Workspace {
        let mut workspace = Workspace::new(1);
        let config = r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#;
        workspace.set_text("canoa.json", config.into());
        for (path, text) in files {
            workspace.set_text(path, (*text).into());
        }
        workspace
    }

    /// The lines that a rename at the end of `needle` in `path` changes, or the reason why there is none.
    fn lines(
        workspace: &mut Workspace,
        path: &str,
        needle: &str,
        new: &str,
    ) -> Result<Vec<String>, String> {
        let (snapshot, built) = check(workspace);
        let id = snapshot.file(path).unwrap();
        let file = built.files.iter().find(|file| file.file == id).unwrap();
        let start = (file.hir.text.find(needle)).unwrap_or_else(|| panic!("{needle}"));
        let offset = (start + needle.len()) as u32;
        let edits = rename(&snapshot, &built, file, offset, new, false)?;
        let mut fork = apply(workspace, &snapshot, &edits);
        let (after, checked) = check(&mut fork);
        same_meaning((&snapshot, &built), (&after, &checked))?;
        let mut changed = Vec::new();
        for file in snapshot.source_files() {
            let (old, new) = (snapshot.text(*file), after.text(*file));
            let pairs = old.lines().zip(new.lines());
            changed.extend(
                pairs
                    .filter(|(old, new)| old != new)
                    .map(|(_, new)| new.trim().to_owned()),
            );
        }
        Ok(changed)
    }

    #[test]
    fn a_rename_changes_every_kind_of_name() {
        let mut workspace = project(&[("src/main.cn", MAIN), ("src/shapes.cn", SHAPES)]);
        let (_, built) = check(&mut workspace);
        assert_eq!(
            (built.diagnostics.iter())
                .filter(|(_, d)| d.severity == Severity::Error)
                .map(|(_, d)| &d.message)
                .collect::<Vec<_>>(),
            Vec::<&String>::new()
        );
        let mut report = String::new();
        for (module, needle, new) in [
            ("main", "let count", "n0"),
            ("main", "value: T, &count", "n"),
            ("main", "type Pair", "Two"),
            ("main", "type Pair<T", "U"),
            ("main", "fn pick<T", "U"),
            ("main", "{ first", "one"),
            ("main", "{ first: low", "one"),
            ("main", "{ first, second", "one"),
            ("main", "= { x", "z"),
            ("main", "{ x: across", "left"),
            ("main", "fn swap", "flip"),
            ("main", "const [low", "least"),
            ("main", "let total", "sum"),
            ("main", "outer", "loop"),
            ("main", "for (const n", "m"),
            ("main", ".Circle(center", "c"),
            ("main", "{ item", "it"),
            ("main", "boxed.item", "it"),
            ("main", "Shape as Form", "Figure"),
            ("main", "import { area, Shape", "Figure"),
            ("main", "* as shapes", "s"),
            ("main", "* as path", "p"),
            ("main", "shapes.limit", "most"),
            ("main", "import { area", "size"),
            ("shapes", ".Circle({ x", "w"),
            ("shapes", "{ x", "left"),
            ("shapes", "type Point", "Spot"),
            ("shapes", "Dot", "Nothing"),
            ("shapes", "Circle(center", "middle"),
            ("shapes", "limit", "most"),
        ] {
            let changed = lines(&mut workspace, &format!("src/{module}.cn"), needle, new).unwrap();
            report.push_str(&format!(
                "# {module}: {needle} -> {new}\n{}\n",
                changed.join("\n")
            ));
        }
        assert_eq!(report, RENAMED);
    }

    const RENAMED: &str = r##"# main: let count -> n0
let n0 = 0
print(boxed.item + pick(x, &n0) + across + y + first + second)
if (form is .Dot) { print(n0) }
# main: value: T, &count -> n
fn pick<T>(value: T, &n: int): T { n += 1; return value }
# main: type Pair -> Two
type Two<T> = { first: T, second: T }
impl Two<T> { fn swap(self): Two<T> { return { first: self.second, second: self.first } } }
const pair: Two<int> = { first: low, second: high }
# main: type Pair<T -> U
type Pair<U> = { first: U, second: U }
impl Pair<U> { fn swap(self): Pair<U> { return { first: self.second, second: self.first } } }
# main: fn pick<T -> U
fn pick<U>(value: U, &count: int): U { count += 1; return value }
# main: { first -> one
type Pair<T> = { one: T, second: T }
impl Pair<T> { fn swap(self): Pair<T> { return { one: self.second, second: self.one } } }
const pair: Pair<int> = { one: low, second: high }
const { one: first, second } = pair.swap()
# main: { first: low -> one
const [one, high]: [int, int] = [1, 2]
const pair: Pair<int> = { first: one, second: high }
# main: { first, second -> one
const { first, second: one } = pair.swap()
print(boxed.item + pick(x, &count) + across + y + first + one)
# main: = { x -> z
const z = 3
const point: Point = { x: z, y: 4 }
print(boxed.item + pick(z, &count) + across + y + first + second)
# main: { x: across -> left
const { x: left, y } = point
print(boxed.item + pick(x, &count) + left + y + first + second)
# main: fn swap -> flip
impl Pair<T> { fn flip(self): Pair<T> { return { first: self.second, second: self.first } } }
const { first, second } = pair.flip()
# main: const [low -> least
const [least, high]: [int, int] = [1, 2]
const pair: Pair<int> = { first: least, second: high }
# main: let total -> sum
let sum = 0
sum += n
print(area(form) + limit + shapes.limit + sum)
# main: outer -> loop
loop: for (const n of [1, 2]) {
if (n == 2) { break loop }
# main: for (const n -> m
outer: for (const m of [1, 2]) {
if (m == 2) { break outer }
total += m
# main: .Circle(center -> c
.Circle(c) => print(c.x),
# main: { item -> it
fn wrap<T>(value: T): { it: T, note: string } { return { it: value, note: "n" } }
print(boxed.it + pick(x, &count) + across + y + first + second)
# main: boxed.item -> it
fn wrap<T>(value: T): { it: T, note: string } { return { it: value, note: "n" } }
print(boxed.it + pick(x, &count) + across + y + first + second)
# main: Shape as Form -> Figure
import { area, Shape as Figure, limit, Point } from "./shapes"
const form: Figure = .Circle(point)
# main: import { area, Shape -> Figure
import { area, Figure as Form, limit, Point } from "./shapes"
export enum Figure { Dot, Circle(center: Point) }
export fn area(shape: Figure): int {
# main: * as shapes -> s
import * as s from "./shapes"
print(area(form) + limit + s.limit + total)
# main: * as path -> p
import * as p from "ts:node:path"
#if (ts) { const base: string = p.basename("a/b"); print(base) }
# main: shapes.limit -> most
import { area, Shape as Form, most, Point } from "./shapes"
print(area(form) + most + shapes.most + total)
export const most = 10
# main: import { area -> size
import { size, Shape as Form, limit, Point } from "./shapes"
print(size(form) + limit + shapes.limit + total)
export fn size(shape: Shape): int {
# shapes: .Circle({ x -> w
.Circle({ x: w, y }) => { return w * y }
# shapes: { x -> left
const point: Point = { left: x, y: 4 }
const { left: across, y } = point
.Circle(center) => print(center.left),
export type Point = { left: int, y: int }
.Circle({ left: x, y }) => { return x * y }
# shapes: type Point -> Spot
import { area, Shape as Form, limit, Spot } from "./shapes"
const point: Spot = { x, y: 4 }
export type Spot = { x: int, y: int }
export enum Shape { Dot, Circle(center: Spot) }
# shapes: Dot -> Nothing
.Nothing => print("dot"),
if (form is .Nothing) { print(count) }
export enum Shape { Nothing, Circle(center: Point) }
.Nothing => { return 0 }
# shapes: Circle(center -> middle
export enum Shape { Dot, Circle(middle: Point) }
# shapes: limit -> most
import { area, Shape as Form, most, Point } from "./shapes"
print(area(form) + most + shapes.most + total)
export const most = 10
"##;

    /// A name that two `#if` branches import from different modules is one name with both declarations.
    #[test]
    fn a_name_of_two_branches_is_renamed_with_its_declarations() {
        let main = "#if (ts) {\n  import { save } from \"./web\"\n} #else {\n  import { save } from \"./app\"\n}\nexport fn main() { save(1) }\n";
        let web = "export fn save(value: int) { print(value) }\n";
        let app = "export fn save(value: int) { print(value + 1) }\n";
        let other = "import { save } from \"./web\"\nexport fn more() { save(2) }\n";
        let mut workspace = project(&[
            ("src/main.cn", main),
            ("src/web.cn", web),
            ("src/app.cn", app),
            ("src/other.cn", other),
        ]);
        for (path, needle) in [
            ("src/main.cn", "main() { save"),
            ("src/main.cn", "import { save"),
            ("src/web.cn", "fn save"),
            ("src/app.cn", "fn save"),
            ("src/other.cn", "more() { save"),
        ] {
            let (snapshot, built) = check(&mut workspace);
            let id = snapshot.file(path).unwrap();
            let file = built.files.iter().find(|file| file.file == id).unwrap();
            let offset = (file.hir.text.find(needle).unwrap() + needle.len()) as u32;
            let found = references(&snapshot, &built, file, offset);
            assert_eq!(found.len(), 7, "{path} {needle}: {found:?}");
            let changed = lines(&mut workspace, path, needle, "store").unwrap();
            assert_eq!(changed.len(), 7, "{path} {needle}: {changed:?}");
        }
        // One of the two is an alias: the exported name behind it stays.
        let main = main.replace("save } from \"./app\"", "persist as save } from \"./app\"");
        let app = app.replace("save", "persist");
        workspace.set_text("src/main.cn", main.into());
        workspace.set_text("src/app.cn", app.into());
        let changed = lines(&mut workspace, "src/main.cn", "main() { save", "store").unwrap();
        assert_eq!(
            changed,
            [
                "import { store } from \"./web\"",
                "import { persist as store } from \"./app\"",
                "export fn main() { store(1) }",
                "import { store } from \"./web\"",
                "export fn more() { store(2) }",
                "export fn store(value: int) { print(value) }",
            ]
        );
        let changed = lines(&mut workspace, "src/app.cn", "fn persist", "keep").unwrap();
        assert_eq!(changed.len(), 2, "{changed:?}");
        // A module alias of two branches changes in both.
        let main = "#if (ts) {\n  import * as m from \"./web\"\n} #else {\n  import * as m from \"./app\"\n}\nexport fn main() { m.save(1) }\n";
        workspace.set_text("src/main.cn", main.into());
        workspace.set_text("src/app.cn", web.into());
        let changed = lines(&mut workspace, "src/main.cn", "main() { m", "store").unwrap();
        assert_eq!(changed.len(), 3, "{changed:?}");
        let changed = lines(&mut workspace, "src/main.cn", "m.save", "store").unwrap();
        assert_eq!(changed.len(), 5, "{changed:?}");
    }

    #[test]
    fn a_rename_that_would_change_the_meaning_is_refused() {
        let extra = r#"import { render } from "ts:./host"
extern type Clock { ts`Date` }
extern fn half(value: int, unit: string): int { ts`return Math.floor(value / 2)` }
extern fn native(): int
let steps = 0
fn run(items: int[]) { for (const steps of items) { print(steps) } }
fn work(): int { const size = 2; steps += size; return steps }
"#;
        let mut workspace = project(&[
            ("src/main.cn", MAIN),
            ("src/shapes.cn", SHAPES),
            ("src/extra.cn", extra),
        ]);
        for (module, needle, new, reason) in [
            ("main", "let count", "1a", "`1a` is not a name."),
            ("main", "let count", "", "`` is not a name."),
            ("main", "let count", "a b", "`a b` is not a name."),
            ("main", "let count", "if", "`if` is not a name."),
            ("main", "let count", "_", "`_` is not a name."),
            (
                "main",
                "let count",
                "cn_x",
                "The rename makes an error at `src/main.cn:11`: `cn_x` starts with a reserved prefix: `cn_`, or `Cn` or `cn` and an upper-case letter.",
            ),
            ("main", "let count", "class", "`class` is not a name."),
            (
                "main",
                "let count",
                "x",
                "The rename makes an error at `src/main.cn:12`: `x` is declared two times in this scope; the first is on line `11`.",
            ),
            (
                "main",
                "let total",
                "count",
                "`count` at `src/main.cn:24` would get another meaning.",
            ),
            (
                "main",
                "let total",
                "print",
                "The rename makes an error at `src/main.cn:19`: `print` is an `int` and cannot be called.",
            ),
            (
                "main",
                "type Pair",
                "Point",
                "The rename makes an error at `src/main.cn:4`: `Point` is declared two times in this scope; the first is on line `1`.",
            ),
            (
                "main",
                "{ first",
                "second",
                "The rename makes an error at `src/main.cn:4`: Field `second` is declared two times.",
            ),
            (
                "main",
                "fn pick<T",
                "int",
                "The rename makes an error at `src/main.cn:8`: Expected `int`, found `int`.",
            ),
            (
                "main",
                "* as shapes",
                "area",
                "The rename makes an error at `src/main.cn:2`: `area` is declared two times in this scope; the first is on line `1`.",
            ),
            (
                "main",
                "main",
                "start",
                "`main` is where the program starts and cannot be renamed.",
            ),
            (
                "main",
                "print",
                "log",
                "`print` belongs to Canoa and cannot be renamed.",
            ),
            (
                "main",
                "path.basename",
                "base",
                "`basename` belongs to a foreign module and cannot be renamed here.",
            ),
            (
                "shapes",
                "limit",
                "area",
                "The rename makes an error at `src/main.cn:1`: `area` is declared two times in this scope; the first is on line `1`.",
            ),
            (
                "shapes",
                "area",
                "wrap",
                "The rename makes an error at `src/main.cn:9`: `wrap` is declared two times in this scope; the first is on line `1`.",
            ),
            (
                "shapes",
                "Dot",
                "Circle",
                "The rename makes an error at `src/main.cn:17`: A variant without a payload is written without parentheses.",
            ),
            (
                "shapes",
                "{ x",
                "y",
                "The rename makes an error at `src/main.cn:13`: Field `y` is written two times.",
            ),
            (
                "extra",
                "render",
                "draw",
                "`render` is a name of `./host`. Give it a local name with `render as other`, then rename that.",
            ),
            (
                "extra",
                "fn half",
                "Math",
                "The target text at `src/extra.cn:3` names `Math`, and a rename does not change target text.",
            ),
            (
                "extra",
                "(value",
                "input",
                "The target text at `src/extra.cn:3` names `value`, and a rename does not change target text.",
            ),
            (
                "extra",
                "fn native",
                "other",
                "`native` is also the name of the native function that it declares, so it cannot be renamed here.",
            ),
            (
                "extra",
                "let steps",
                "size",
                "The rename makes an error at `src/extra.cn:7`: `size` is a `const`. Declare it with `let` to change it.",
            ),
        ] {
            let path = format!("src/{module}.cn");
            let found = lines(&mut workspace, &path, needle, new);
            assert_eq!(found, Err(reason.to_owned()), "{module}: {needle} -> {new}");
        }
        for (needle, new) in [
            (", unit", "label"),
            ("type Clock", "Date"),
            ("fn work", "job"),
        ] {
            assert!(
                lines(&mut workspace, "src/extra.cn", needle, new).is_ok(),
                "{needle}"
            );
        }
    }

    #[test]
    fn a_rename_of_a_variant_changes_its_quoted_entries() {
        let main = r#"enum Attribute { id(value: string), from Named(name: string, value: string) }
fn show(list: Attribute[]) { for (const one of list) { print(one is .id) } }
export fn main() {
  show({ "id": "a", "data-id": "b" })
  show({ id: "c" })
}
"#;
        let mut workspace = project(&[("src/main.cn", main)]);
        let renamed = [
            "enum Attribute { key(value: string), from Named(name: string, value: string) }",
            "fn show(list: Attribute[]) { for (const one of list) { print(one is .key) } }",
            r#"show({ "key": "a", "data-id": "b" })"#,
            r#"show({ key: "c" })"#,
        ];
        for needle in ["{ id", r#"{ "id"#, "show({ id"] {
            let changed = lines(&mut workspace, "src/main.cn", needle, "key");
            assert_eq!(changed.unwrap(), renamed, "{needle}");
        }
        let changed = lines(&mut workspace, "src/main.cn", r#""data-id"#, "key");
        let reason = r#""data-id" is a text, and no variant has this name."#;
        assert_eq!(changed, Err(reason.to_owned()));
        // The new name must not take an entry that was data.
        let other = main.replace(r#", "data-id": "b" })"#, " })\n  show({ \"key\": \"b\" })");
        workspace.set_text("src/main.cn", other.into());
        let changed = lines(&mut workspace, "src/main.cn", "{ id", "key");
        let reason = r#"`key` at `src/main.cn:5` would get another meaning."#;
        assert_eq!(changed, Err(reason.to_owned()));
    }
}
