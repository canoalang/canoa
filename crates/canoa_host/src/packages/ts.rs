//! The npm packages of a project: the specifiers of its manifests, and the type names of the environment. The
//! TypeScript engine gives the names of a module.
use super::*;

pub(super) fn specifiers(root: &Path, file: &Path, typed: &str) -> Vec<NativeName> {
    let module = |name: String| NativeName::new(name, NativeKind::Module);
    if typed.starts_with('.') {
        return files(file, typed).into_iter().map(module).collect();
    }
    let mut found: Vec<_> = ["global", "./", "../"].map(String::from).into();
    // Each folder above the project can hold a manifest and packages, as in a workspace.
    for dir in root.ancestors() {
        let Some(manifest) = read(&dir.join("package.json")) else {
            continue;
        };
        for name in canoa_project::npm_dependencies(&manifest) {
            let Some(manifest) = root
                .ancestors()
                .find_map(|dir| read(&dir.join("node_modules").join(&name).join("package.json")))
            else {
                continue;
            };
            // `@types/x` gives the types of `x`.
            if let Some(typed) = name.strip_prefix("@types/") {
                if typed != "node" {
                    found.push(match typed.split_once("__") {
                        Some((scope, name)) => format!("@{scope}/{name}"),
                        None => typed.to_string(),
                    });
                }
                continue;
            }
            let paths = canoa_project::npm_exports(&manifest).into_iter();
            found.extend(paths.map(|path| format!("{name}{path}")));
        }
    }
    let node = root
        .ancestors()
        .map(|dir| dir.join("node_modules/@types/node"))
        .find(|dir| dir.is_dir());
    if let Some(node) = node {
        // `fs/promises.d.ts` declares the module `node:fs/promises`.
        for (name, path) in entries(&node) {
            if let Some(name) = name.strip_suffix(".d.ts") {
                let text = read(&path).unwrap_or_default();
                if text.contains(&format!("declare module \"node:{name}\"")) {
                    found.push(format!("node:{name}"));
                }
            } else if !name.starts_with('.') && path.is_dir() {
                for (part, path) in entries(&path) {
                    let module = part
                        .strip_suffix(".d.ts")
                        .map(|part| format!("{name}/{part}"));
                    let Some(module) = module else { continue };
                    let text = read(&path).unwrap_or_default();
                    if text.contains(&format!("declare module \"node:{module}\"")) {
                        found.push(format!("node:{module}"));
                    }
                }
            }
        }
    }
    found.into_iter().map(module).collect()
}

/// The TypeScript and JavaScript files, and the folders, in the folder that `typed` names from the Canoa file.
fn files(file: &Path, typed: &str) -> Vec<String> {
    let folder = typed.rfind('/').map_or("", |end| &typed[..=end]);
    let Some(own) = file.parent().filter(|_| !folder.is_empty()) else {
        return vec!["./".into(), "../".into()];
    };
    entries(&own.join(folder))
        .into_iter()
        .filter(|(name, _)| !name.starts_with('.') && name != "node_modules")
        .filter_map(|(name, path)| {
            if path.is_dir() {
                return Some(format!("{folder}{name}/"));
            }
            let kinds = [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"];
            let generated = name.ends_with(".cn.ts") || name.ends_with(".d.ts");
            (kinds.iter().any(|kind| name.ends_with(kind)) && !generated)
                .then(|| format!("{folder}{name}"))
        })
        .collect()
}

/// Whether the `lib` of the project has the DOM: a `tsconfig.json` names it, or names no `lib`, whose default has it.
/// With no `tsconfig.json`, the check has only the names of ECMAScript (interop, section 12.2).
fn has_dom(root: &Path) -> bool {
    let configs = entries(root).into_iter();
    let configs =
        configs.filter(|(name, _)| name.starts_with("tsconfig") && name.ends_with(".json"));
    let texts: Vec<_> = configs
        .filter_map(|(_, path)| read(&path))
        .map(|text| text.to_ascii_lowercase())
        .collect();
    let named = |word: &str| texts.iter().any(|text| text.contains(word));
    named("\"dom\"") || !texts.is_empty() && !named("\"lib\"")
}

/// The global types of the `lib` files of the project's `typescript`: the engine gives only the global values.
pub(super) fn globals(root: &Path) -> Vec<NativeName> {
    let Some(folder) = crate::typescript::lib_folder(root) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let dom = has_dom(root);
    for (name, path) in entries(&folder) {
        if !name.starts_with("lib.es") && !(dom && name == "lib.dom.d.ts") {
            continue;
        }
        for line in read(&path).unwrap_or_default().lines() {
            let line = line.strip_prefix("declare ").unwrap_or(line);
            let Some(rest) = line
                .strip_prefix("interface ")
                .or_else(|| line.strip_prefix("type "))
            else {
                continue;
            };
            let end = rest
                .find(|c: char| !c.is_alphanumeric() && c != '_' && c != '$')
                .unwrap_or(rest.len());
            if end > 0 {
                found.push(NativeName::new(&rest[..end], NativeKind::Type));
            }
        }
    }
    found
}
