//! `pnpm-workspace.yaml`, and the packages of a workspace. They have one lockfile together, and `canoa install` does
//! not write it yet.

use crate::json::{object, words};

/// Whether a folder belongs to the workspace of a folder above it, with the texts of `package.json` and
/// `pnpm-workspace.yaml` there, or empty texts. `path` leads from the workspace to the folder.
pub fn covers(package: &str, workspace: &str, path: &str) -> bool {
    let fields = object(package).unwrap_or_default();
    let mut patterns: Vec<String> = Vec::new();
    // npm and bun have an array here, and yarn also `{ "packages": [] }`.
    let inner = fields.get("workspaces").and_then(|value| value.as_object());
    let own = words(&fields, "workspaces").into_iter();
    patterns.extend(
        own.chain(inner.into_iter().flat_map(|inner| words(inner, "packages")))
            .map(str::to_string),
    );
    patterns.extend(setting(workspace, "packages"));

    let path: Vec<&str> = path.split('/').collect();
    let mut is_in = false;
    for pattern in &patterns {
        let (pattern, adds) = match pattern.strip_prefix('!') {
            Some(pattern) => (pattern, false),
            None => (pattern.as_str(), true),
        };
        let parts: Vec<&str> = pattern
            .trim_start_matches("./")
            .trim_end_matches('/')
            .split('/')
            .collect();
        if matches(&parts, &path) {
            is_in = adds;
        }
    }
    is_in
}

fn matches(pattern: &[&str], path: &[&str]) -> bool {
    match (pattern, path) {
        ([], []) => true,
        (["**", rest @ ..], _) => (0..=path.len()).any(|skip| matches(rest, &path[skip..])),
        ([part, pattern @ ..], [name, path @ ..]) => is_like(part, name) && matches(pattern, path),
        _ => false,
    }
}

/// The value of a key of `pnpm-workspace.yaml`, or its list. The file can have every form of YAML around it.
pub(crate) fn setting(workspace: &str, key: &str) -> Vec<String> {
    let clean = |text: &str| text.trim().trim_matches(['"', '\'']).to_string();
    let mut lines = workspace
        .lines()
        .map(|line| line.split(" #").next().unwrap_or(line).trim_end());
    let Some(value) = lines.find_map(|line| line.strip_prefix(key)?.strip_prefix(':')) else {
        return Vec::new();
    };
    let value = value.trim();
    if let Some(items) = value
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
    {
        let items = items.split(',').map(clean);
        return items.filter(|item| !item.is_empty()).collect();
    }
    if !value.is_empty() {
        return vec![clean(value)];
    }
    let lines = lines.map(str::trim);
    let lines = lines.filter(|line| !line.is_empty() && !line.starts_with('#'));
    let items = lines.map_while(|line| line.strip_prefix('-'));
    items.map(clean).collect()
}

/// `*` in a name stands for any text.
pub(crate) fn is_like(pattern: &str, name: &str) -> bool {
    let Some((start, rest)) = pattern.split_once('*') else {
        return pattern == name;
    };
    let Some(mut name) = name.strip_prefix(start) else {
        return false;
    };
    let mut parts = rest.split('*').peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            return name.ends_with(part);
        }
        let Some(at) = name.find(part) else {
            return false;
        };
        name = &name[at + part.len()..];
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_workspace_covers_the_folders_of_its_patterns() {
        let npm =
            r#"{"workspaces":["packages/*","./apps/web/","tools/**","!packages/old","x-*-y"]}"#;
        for (path, is_in) in [
            ("packages/a", true),
            ("packages/a/b", false),
            ("packages/old", false),
            ("apps/web", true),
            ("apps/api", false),
            ("tools/a/b", true),
            ("x-1-y", true),
            ("x-1", false),
        ] {
            assert_eq!(covers(npm, "", path), is_in, "{path}");
        }
        assert!(covers(r#"{"workspaces":{"packages":["a"]}}"#, "", "a"));
        let pnpm = "catalog:\n  a: 1\npackages:\n  # all\n  - 'packages/*'\n\n  - \"apps/*\" # two\nonlyBuiltDependencies:\n  - b\n";
        assert!(covers("", pnpm, "packages/a"));
        assert!(covers("", pnpm, "apps/a"));
        assert!(!covers("", pnpm, "b"));
        assert!(!covers("", "", "a"));
        assert!(!covers("no json", "packages: {", "a"));
        assert!(covers("", "packages: ['a', \"b/*\"]\n", "b/c"));
    }
}
