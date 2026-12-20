//! The rows of the imports of TypeScript (`language/typescript-forms.md`, section 9): their messages and fixes
//! name the files and the exports of the project.

use canoa_base::{Diagnostic, FileId, Fix, Span, TextEdit};
use canoa_check::{FileHir, ImportNames, ImportTarget, Vis};

use crate::Snapshot;
use crate::project::{join, parent};

impl Snapshot {
    /// Gives the error of an import whose form is a row the text and the fix of the row.
    pub(crate) fn import_row(&self, file: FileId, hir: &FileHir, diagnostic: &mut Diagnostic) {
        let code = diagnostic.code.0;
        if !matches!(code, 2201 | 2705 | 2706) {
            return;
        }
        let sites = hir.index.imports.iter().enumerate();
        let Some((index, site)) = sites.into_iter().find(|(_, site)| {
            site.whole.start <= diagnostic.span.start && diagnostic.span.end <= site.whole.end
        }) else {
            return;
        };
        let import = &hir.summary.imports[index];
        let spec = &*import.spec;
        let source = |span: Span| &hir.text[span.start as usize..span.end as usize];
        let edit = |span: Span, text: String, title: String, safe: bool| Fix {
            title,
            edits: vec![TextEdit { file, span, text }],
            safe,
        };
        if code == 2201 {
            if !spec.starts_with('.') {
                return;
            }
            let path = |spec: &str| join(parent(self.path(file)), spec);
            let quoted = source(site.specifier);
            let end = site.specifier.end - u32::from(quoted.ends_with(['"', '\'']));
            let sources = || self.source_files().iter().map(|&file| self.path(file));
            let module = |path: &str| {
                sources().any(|file| {
                    file.strip_prefix(path)
                        .is_some_and(|rest| matches!(rest, ".cn" | ".canoa"))
                })
            };
            let ending = [".js", ".ts", ".mjs", ".mts"]
                .into_iter()
                .find_map(|ending| Some((spec.strip_suffix(ending)?, ending)));
            if let Some((bare, ending)) = ending
                && path(bare).is_some_and(|path| module(&path))
            {
                diagnostic.message =
                    format!("An import names the module by its path, without `.js`: `\"{bare}\"`.");
                let span = Span::new(end - ending.len() as u32, end);
                diagnostic.fixes = vec![edit(
                    span,
                    String::new(),
                    format!("Write `\"{bare}\"`"),
                    true,
                )];
            } else if let Some(folder) = path(spec)
                && sources().any(|file| {
                    file.strip_prefix(&*folder)
                        .is_some_and(|rest| rest.starts_with('/'))
                })
            {
                let index = module(&format!("{folder}/index"));
                let name = if index { "index" } else { "file" };
                diagnostic.message =
                    format!("An import names a file, not a folder: `\"{spec}/{name}\"`.");
                diagnostic.fixes = index
                    .then(|| {
                        let title = format!("Write `\"{spec}/index\"`");
                        edit(Span::new(end, end), "/index".into(), title, true)
                    })
                    .into_iter()
                    .collect();
            }
            return;
        }
        let Some(ImportTarget::Module(target)) = self.import_target(file, index) else {
            return;
        };
        let Some(target) = self.slot(*target) else {
            return;
        };
        let decls = target.hir.summary.decls.iter();
        let mut exports: Vec<&str> = decls
            .filter(|decl| {
                decl.vis != Vis::Private && decl.owner.is_none() && !decl.name.is_empty()
            })
            .map(|decl| &*decl.name)
            .collect();
        for import in &target.hir.summary.imports {
            if let ImportNames::ReExport(names) = &import.names {
                exports.extend(names.iter().map(|name| &**name));
            }
        }
        let whole = source(site.whole);
        match &import.names {
            ImportNames::ReExportAll(alias) => {
                let names = exports.join(", ");
                let hole = if names.is_empty() || names.chars().count() > 40 {
                    "names"
                } else {
                    &names
                };
                diagnostic.message = match alias {
                    Some(alias) => format!(
                        "Canoa has no `export * as {alias}`. List the names, `export {{ {hole} }} from \"{spec}\"`, or import the module where it is used: `import * as {alias} from \"{spec}\"`."
                    ),
                    None => format!(
                        "Canoa has no `export *`. List the names: `export {{ {hole} }} from \"{spec}\"`."
                    ),
                };
                if alias.is_none()
                    && !exports.is_empty()
                    && let Some(star) = whole.find('*')
                {
                    let star = site.whole.start + star as u32;
                    diagnostic.fixes = vec![edit(
                        Span::new(star, star + 1),
                        format!("{{ {names} }}"),
                        "List the names".into(),
                        false,
                    )];
                }
            }
            ImportNames::Default(name) if exports.contains(&&**name) => {
                let Some(at) = whole.find(&**name) else {
                    return;
                };
                let start = site.whole.start + at as u32;
                let rest = &whole[at + name.len()..];
                // `import x, { y } from "./m"`: the name joins the list.
                let list = rest
                    .trim_start()
                    .strip_prefix(',')
                    .and_then(|rest| rest.trim_start().strip_prefix('{'));
                let (length, text) = match list {
                    Some(list) => (whole.len() - at - list.len(), format!("{{ {name},")),
                    None => (name.len(), format!("{{ {name} }}")),
                };
                diagnostic.fixes = vec![edit(
                    Span::new(start, start + length as u32),
                    text,
                    format!("Write `{{ {name} }}`"),
                    false,
                )];
            }
            _ => {}
        }
    }
}
