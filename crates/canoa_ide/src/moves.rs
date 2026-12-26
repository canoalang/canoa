//! The imports that name a file that moves (editors and LSP, section 3.17).
use super::*;
use canoa_check::ImportTarget;

/// The edits that keep each import when files move. `moved` gives the new path of a file that moves. The edits are
/// in the files at their old paths.
pub fn move_imports(snapshot: &Snapshot, moved: &dyn Fn(&str) -> Option<String>) -> Vec<TextEdit> {
    let mut edits = Vec::new();
    for &file in snapshot.source_files() {
        let Some(hir) = snapshot.hir(file) else {
            continue;
        };
        let from = moved(snapshot.path(file));
        for (index, site) in hir.index.imports.iter().enumerate() {
            let target = match snapshot.import_target(file, index) {
                Some(ImportTarget::Module(target)) => target,
                Some(ImportTarget::Foreign { spec, .. }) => {
                    if let Some(new) =
                        moved_native(snapshot.path(file), from.as_deref(), spec, moved)
                    {
                        let written =
                            &hir.text[site.specifier.start as usize..site.specifier.end as usize];
                        edits.push(TextEdit {
                            file,
                            span: site.specifier,
                            text: written.replacen(&**spec, &new, 1),
                        });
                    }
                    continue;
                }
                _ => continue,
            };
            if target.is_declaration() {
                continue;
            }
            let to = moved(snapshot.path(*target));
            if from.is_none() && to.is_none() {
                continue;
            }
            let written = &hir.text[site.specifier.start as usize..site.specifier.end as usize];
            let old = written.trim_matches('"');
            let to = to.as_deref().unwrap_or(snapshot.path(*target));
            let from = from.as_deref().unwrap_or(snapshot.path(file));
            let Some(new) = moved_specifier(snapshot, *target, old, from, to) else {
                continue;
            };
            if new != old {
                edits.push(TextEdit {
                    file,
                    span: site.specifier,
                    text: written.replacen(old, &new, 1),
                });
            }
        }
    }
    edits
}

/// The new path of a native file that the module at `old` imports with the relative path `spec`; `None` when it keeps
/// its path.
fn moved_native(
    old: &str,
    from: Option<&str>,
    spec: &str,
    moved: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    if !(spec.starts_with("./") || spec.starts_with("../")) {
        return None;
    }
    let mut parts: Vec<_> = old.split('/').collect();
    parts.pop();
    for part in spec.split('/') {
        match part {
            "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    let target = parts.join("/");
    let to = moved(&target);
    if from.is_none() && to.is_none() {
        return None;
    }
    let new = relative_module(from.unwrap_or(old), to.as_deref().unwrap_or(&target));
    (new != relative_module(old, &target)).then_some(new)
}

/// The specifier of the module that moves to `to`, for a file at `from`; `None` when it leaves its package.
fn moved_specifier(
    snapshot: &Snapshot,
    target: FileId,
    old: &str,
    from: &str,
    to: &str,
) -> Option<String> {
    let extension = [".cn", ".canoa"]
        .into_iter()
        .find(|end| to.ends_with(end))?;
    let module = to.strip_suffix(extension)?;
    let package = &snapshot.project().packages[snapshot.package_index(target)?];
    let source = package.source.as_ref();
    let inside = |path: &str| -> Option<usize> {
        let rest = path.strip_prefix(source)?;
        (source.is_empty() || rest.starts_with('/')).then_some(source.len())
    };
    let start = inside(to)?;
    let module = if old.starts_with('.') {
        inside(from)?;
        relative_module(from, module)
    } else {
        let name = old.split('/').next()?;
        format!("{name}/{}", module[start..].trim_start_matches('/'))
    };
    let written = [".cn", ".canoa"].iter().any(|end| old.ends_with(end));
    Some(if written {
        format!("{module}{extension}")
    } else {
        module
    })
}

/// The relative path of a module, given with no extension, from the file at `from`.
pub(crate) fn relative_module(from: &str, module: &str) -> String {
    let folder: Vec<_> = from
        .rsplit_once('/')
        .map_or("", |(folder, _)| folder)
        .split('/')
        .collect();
    let folder: Vec<_> = folder.into_iter().filter(|part| !part.is_empty()).collect();
    let to: Vec<_> = module.split('/').collect();
    let common = folder.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut parts = vec![".."; folder.len() - common];
    parts.extend_from_slice(&to[common..]);
    let relative = parts.join("/");
    if relative.starts_with('.') {
        relative
    } else {
        format!("./{relative}")
    }
}
