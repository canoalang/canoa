//! Pure breadth-first package discovery and validation (PRJ4).
use crate::Package;
use crate::project::{Dependency, ProjectFile, join, read_project};
use crate::workspace::ROOT;
use canoa_base::{Code, Diagnostic, FileId, Fix, FxHashMap, TextEdit};
use std::sync::Arc;

pub(crate) struct Graph {
    pub packages: Vec<Package>,
    pub pending: Vec<Box<str>>,
    pub diagnostics: Vec<(FileId, Diagnostic)>,
}

pub(crate) fn build(
    root: &ProjectFile,
    manifests: &FxHashMap<Box<str>, (FileId, Arc<str>)>,
    build_files: &FxHashMap<Box<str>, Vec<&'static str>>,
    root_folder: &str,
) -> Graph {
    let mut graph = Graph {
        packages: vec![Package {
            name: root.name.clone(),
            dir: "".into(),
            source: root.source.clone(),
            main: root.main.clone(),
            deps: Vec::new(),
        }],
        pending: Vec::new(),
        diagnostics: root
            .diagnostics
            .iter()
            .cloned()
            .map(|d| (ROOT, d))
            .collect(),
    };
    if graph.packages[0].name.is_empty() {
        graph.packages[0].name = root_folder.rsplit('/').next().unwrap_or("").into();
    }
    let mut parsed = vec![(ROOT, root.clone())];
    let mut first: Vec<Option<(FileId, Dependency)>> = vec![None];
    let mut parent = 0;
    while parent < graph.packages.len() {
        let (file, config) = parsed[parent].clone();
        for dependency in config.dependencies {
            // The path `.` is checked and empty: the package itself, which is a cycle.
            let dir = join(
                &graph.packages[parent].dir,
                &format!("./{}", dependency.path),
            )
            .expect("validated relative path");
            let dir = canonical(root_folder, &dir);
            let path = join(&dir, "canoa.json").expect("manifest name");
            let Some((id, text)) = manifests.get(path.as_str()) else {
                if !graph.pending.iter().any(|p| p.as_ref() == path) {
                    graph.pending.push(path.into());
                }
                graph.diagnostics.push((
                    file,
                    Diagnostic::new(
                        Code(5105),
                        dependency.value_span,
                        format!("The dependency folder `{dir}` has no canoa.json."),
                    ),
                ));
                continue;
            };
            let child =
                if let Some(index) = graph.packages.iter().position(|p| p.dir.as_ref() == dir) {
                    index
                } else {
                    let files = build_files.get(path.as_str());
                    let config = read_project(text, files.map_or(&[], |files| files));
                    graph
                        .diagnostics
                        .extend(config.diagnostics.iter().cloned().map(|d| (*id, d)));
                    let index = graph.packages.len();
                    graph.packages.push(Package {
                        name: config.name.clone(),
                        dir: dir.clone().into(),
                        source: join(
                            &dir,
                            if config.source.is_empty() {
                                "."
                            } else {
                                &config.source
                            },
                        )
                        .unwrap()
                        .into(),
                        main: None,
                        deps: Vec::new(),
                    });
                    parsed.push((*id, config));
                    first.push(Some((file, dependency.clone())));
                    index
                };
            let name = &graph.packages[child].name;
            // A manifest that is no JSON has its own error, and its name is not known.
            let unread =
                (parsed[child].1.diagnostics.iter()).any(|d| matches!(d.code.0, 5001 | 5002));
            if name.is_empty() && !unread {
                graph.diagnostics.push((
                    file,
                    Diagnostic::new(
                        Code(5107),
                        dependency.value_span,
                        format!("The dependency `{dir}` needs a package name."),
                    ),
                ));
            } else if !unread && name != &dependency.name {
                let mut diagnostic = Diagnostic::new(
                    Code(5108),
                    dependency.key_span,
                    format!(
                        "The dependency key `{}` must match its package name `{name}`.",
                        dependency.name
                    ),
                );
                diagnostic.fixes.push(Fix {
                    title: format!("Rename the dependency to `{name}`"),
                    edits: vec![TextEdit {
                        file,
                        span: dependency.key_span,
                        text: format!("\"{name}\""),
                    }],
                    safe: false,
                });
                graph.diagnostics.push((file, diagnostic));
            }
            graph.packages[parent].deps.push((dependency.name, child));
        }
        parent += 1;
    }
    for child in 1..graph.packages.len() {
        let (file, entry) = first[child].as_ref().unwrap();
        let package = &graph.packages[child];
        if !package.name.is_empty()
            && graph.packages[..child]
                .iter()
                .any(|p| p.name.replace('-', "_") == package.name.replace('-', "_"))
        {
            graph.diagnostics.push((
                *file,
                Diagnostic::new(
                    Code(5109),
                    entry.key_span,
                    format!("Duplicate package name `{}`.", package.name),
                ),
            ));
        }
        for target in &root.targets {
            let config = &parsed[child].1;
            let unread = (config.diagnostics.iter()).any(|d| matches!(d.code.0, 5001 | 5002));
            if !unread && !config.targets.iter().any(|t| t.target == target.target) {
                graph.diagnostics.push((
                    *file,
                    Diagnostic::new(
                        Code(5110),
                        entry.value_span,
                        format!(
                            "Package `{}` does not promise target `{}`.",
                            package.name,
                            crate::target_name(target.target)
                        ),
                    ),
                ));
            }
        }
    }
    cycles(&mut graph, root);
    graph
}

fn cycles(graph: &mut Graph, root: &ProjectFile) {
    let mut seen = vec![false; graph.packages.len()];
    let mut active = vec![false; graph.packages.len()];
    let mut stack = vec![(0usize, 0usize, canoa_base::Span::default())];
    seen[0] = true;
    active[0] = true;
    while let Some(&(node, edge, first)) = stack.last() {
        if edge == graph.packages[node].deps.len() {
            active[node] = false;
            stack.pop();
            continue;
        }
        stack.last_mut().unwrap().1 += 1;
        let (name, child) = &graph.packages[node].deps[edge];
        let child = *child;
        let span = if node == 0 {
            root.dependencies
                .iter()
                .find(|d| &d.name == name)
                .unwrap()
                .value_span
        } else {
            first
        };
        if active[child] {
            let start = stack
                .iter()
                .position(|(node, _, _)| *node == child)
                .unwrap();
            let names = stack[start..]
                .iter()
                .map(|(node, _, _)| format!("`{}`", graph.packages[*node].name))
                .chain(std::iter::once(format!("`{}`", graph.packages[child].name)))
                .collect::<Vec<_>>()
                .join(" -> ");
            graph.diagnostics.push((
                ROOT,
                Diagnostic::new(Code(5106), span, format!("Dependency cycle: {names}.")),
            ));
        } else if !seen[child] {
            seen[child] = true;
            active[child] = true;
            stack.push((child, 0, span));
        }
    }
}

fn canonical(root: &str, path: &str) -> String {
    if root.is_empty() {
        return path.to_string();
    }
    let base = join(root, ".").unwrap();
    let target = join(root, if path.is_empty() { "." } else { path }).unwrap();
    let base: Vec<_> = base.split('/').collect();
    let target: Vec<_> = target.split('/').collect();
    let same = base.iter().zip(&target).take_while(|(a, b)| a == b).count();
    std::iter::repeat_n("..", base.len() - same)
        .chain(target[same..].iter().copied())
        .collect::<Vec<_>>()
        .join("/")
}
