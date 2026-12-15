//! Project setup (PRJ3; CLI sections 4.14 and 12.8). Existing files belong to the user.

use super::*;
use canoa_project::{init_config, init_has_package, init_tsconfig};

const BUILD: &str = include_str!("templates/build.rs.txt");
const JVM: &str = include_str!("templates/gradle-jvm.kts.txt");
const ANDROID: &str = include_str!("templates/gradle-android.kts.txt");
// Temporary M1 transition; the full canonical templates remain for M4-03.
const MAIN: &str = include_str!("templates/m1-main.cn.txt");
const GREET: &str = include_str!("templates/m1-greet.cn.txt");
const INCLUDE: &str = "include!(concat!(env!(\"OUT_DIR\"), \"/canoa/cn_root.rs\"));\n";
const IGNORE: &str =
    "# Canoa: tool files, except the recorded API (MOD2)\n.canoa/*\n!.canoa/api/\n";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ecosystem {
    Cargo,
    Swift,
    Gradle,
    Vite,
    Node,
}

pub(super) fn execute(cwd: &Path, extension: &str, report: &mut Report) -> Result<(), Failure> {
    let clock = Stopwatch::start();
    if exists(&cwd.join("canoa.json"))? {
        return Err(usage("canoa.json already exists here."));
    }
    let (ecosystem, marker) = detect(cwd)?;
    let package = read(cwd, "package.json")?;
    let install = package
        .as_deref()
        .map(init_has_package)
        .transpose()
        .map_err(|e| usage(format!("package.json: {e}")))?
        == Some(false);
    let mut files: Vec<(String, String)> = Vec::new();
    let mut instructions = Vec::new();
    let (target, source, native, platform) = match ecosystem {
        Ecosystem::Cargo => {
            if exists(&cwd.join("build.rs"))? {
                report
                    .notes
                    .push((None, "Skipped existing build.rs.".into()));
                instructions.push(("build.rs".into(), BUILD.into()));
            } else {
                files.push(("build.rs".into(), BUILD.into()));
            }
            if exists(&cwd.join("src/lib.rs"))? {
                report
                    .notes
                    .push((None, "Skipped existing src/lib.rs.".into()));
                instructions.push(("src/lib.rs".into(), INCLUDE.into()));
            } else {
                files.push(("src/lib.rs".into(), INCLUDE.into()));
            }
            instructions.push((
                "Cargo.toml".into(),
                "[profile.release]\nopt-level = 3\nlto = \"fat\"\ncodegen-units = 1\n".into(),
            ));
            (Target::Rust, "src".into(), String::new(), "")
        }
        Ecosystem::Swift => {
            let mut target = None;
            for (path, directory) in canoa_host::folder_entries(&cwd.join("Sources"))
                .map_err(host)?
                .unwrap_or_default()
            {
                if directory && !exists(&path.join("main.swift"))? {
                    target = path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .map(str::to_owned);
                    if target.is_some() {
                        break;
                    }
                }
            }
            let target = target.ok_or_else(|| {
                usage("No library target folder without main.swift was found under Sources/.")
            })?;
            instructions.push((
                "Package.swift".into(),
                format!("In the target `{target}`, add:\nexclude: [\"canoa\"]\n"),
            ));
            (Target::Swift, format!("Sources/{target}/canoa"), target, "")
        }
        Ecosystem::Gradle => {
            let build_name = first_existing(cwd, &["build.gradle.kts", "build.gradle"])?
                .unwrap_or("build.gradle.kts");
            let build = read(cwd, build_name)?.unwrap_or_default();
            let android = build.contains("com.android");
            let group = gradle_group(&build).unwrap_or_else(|| default_package(cwd));
            instructions.push((
                "build.gradle.kts".into(),
                if android { ANDROID } else { JVM }.into(),
            ));
            if build_name.ends_with(".gradle") {
                instructions.push((build_name.into(), "The hook above uses Kotlin DSL. Merge its equivalent into this Groovy build, or migrate the build file to build.gradle.kts.\n".into()));
            }
            (
                Target::Kotlin,
                "src/main/canoa".into(),
                group,
                if android { "android" } else { "jvm" },
            )
        }
        Ecosystem::Vite => {
            instructions.push((marker.into(), "import canoa from \"canoa/vite\";\n\n// Place canoa() first in plugins and worker.plugins:\nplugins: [canoa(), /* existing plugins */],\nworker: { plugins: () => [canoa(), /* existing worker plugins */] },\n".into()));
            (Target::Ts, "src".into(), String::new(), "browser")
        }
        Ecosystem::Node => (Target::Ts, "src".into(), String::new(), "node"),
    };
    // Validate names using the existing project model before creating any file.
    let manifest = init_config(target, &source, &native, platform);
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", Arc::from(manifest.as_str()));
    if let Some((_, diagnostic)) = workspace
        .snapshot()
        .project_diagnostics()
        .into_iter()
        .find(|(_, d)| d.severity == Severity::Error)
    {
        return Err(usage(diagnostic.message));
    }
    let seed = canoa_host::folder_entries(&cwd.join(&source))
        .map_err(host)?
        .is_none_or(|entries| entries.is_empty());
    if seed {
        files.push((format!("{source}/greet.{extension}"), GREET.into()));
        files.push((format!("{source}/main.{extension}"), MAIN.into()));
        report.notes.push((
            None,
            "Created the M1 scalar starter (greet and a parameterless main).".into(),
        ));
        if ecosystem == Ecosystem::Cargo {
            instructions.push(("src/main.rs".into(), "When adding a Rust executable, call the library's canoa::main::cn_main(std::env::args_os().skip(1)) and exit with its returned status.\n".into()));
        }
    }
    if matches!(ecosystem, Ecosystem::Node | Ecosystem::Vite) {
        let config = typescript_config(cwd, &source, seed.then_some(extension), &mut instructions)?;
        if let Some(config) = config {
            let text = if ecosystem == Ecosystem::Vite {
                let relative = relative(
                    cwd.join(&config).parent().unwrap_or(cwd),
                    &cwd.join(".canoa/tsconfig.json"),
                );
                let relative = if relative.starts_with("../") {
                    relative
                } else {
                    format!("./{relative}")
                };
                format!("\"extends\": \"{relative}\"\n")
            } else {
                "When Node runs .ts files, set compilerOptions:\n{ \"allowImportingTsExtensions\": true, \"noEmit\": true }\nWhen tsc writes JavaScript instead:\n{ \"rewriteRelativeImportExtensions\": true }\n".into()
            };
            instructions.push((config, text));
        }
        if ecosystem == Ecosystem::Node {
            instructions.push(("package.json".into(), format!("\"scripts\": {{\n  \"start\": \"canoa build && node src/entry.ts\",\n  \"dev\": \"canoa watch\"\n}}\n\nIn src/entry.ts, import the generated main.{extension}.ts and call its cn_main entry.\n")));
        }
    }
    instructions.push((".gitignore".into(), IGNORE.into()));
    if install {
        instructions.push((
            "package.json".into(),
            format!(
                "npm install --save-dev --save-exact canoa@{}\n",
                env!("CARGO_PKG_VERSION")
            ),
        ));
    }
    // The configuration is the completion marker: write it after the source and hooks.
    files.push(("canoa.json".into(), manifest));
    for (path, text) in files {
        if canoa_host::create_file(&cwd.join(&path), text.as_bytes()).map_err(host)? {
            report.written += 1;
        } else {
            report
                .notes
                .push((None, format!("Skipped existing {path}.")));
        }
    }
    report.instructions = instructions;
    report.timings.push(("init".into(), clock.elapsed()));
    Ok(())
}

fn host(error: HostError) -> Failure {
    error.to_string().into()
}
fn usage(message: impl Into<String>) -> Failure {
    Failure {
        kind: "usage",
        message: message.into(),
    }
}
fn exists(path: &Path) -> Result<bool, Failure> {
    canoa_host::path_exists(path).map_err(host)
}
fn read(cwd: &Path, path: &str) -> Result<Option<Arc<str>>, Failure> {
    canoa_host::read_text(&cwd.join(path)).map_err(host)
}
fn first_existing<'a>(cwd: &Path, paths: &'a [&str]) -> Result<Option<&'a str>, Failure> {
    for &path in paths {
        if exists(&cwd.join(path))? {
            return Ok(Some(path));
        }
    }
    Ok(None)
}
fn detect(cwd: &Path) -> Result<(Ecosystem, &'static str), Failure> {
    for (kind, paths) in [
        (Ecosystem::Cargo, &["Cargo.toml"][..]),
        (Ecosystem::Swift, &["Package.swift"][..]),
        (
            Ecosystem::Gradle,
            &[
                "settings.gradle.kts",
                "settings.gradle",
                "build.gradle.kts",
                "build.gradle",
            ][..],
        ),
        (
            Ecosystem::Vite,
            &["vite.config.ts", "vite.config.js", "vite.config.mjs"][..],
        ),
        (Ecosystem::Node, &["package.json"][..]),
    ] {
        if let Some(path) = first_existing(cwd, paths)? {
            return Ok((kind, path));
        }
    }
    Err(usage(
        "No Cargo.toml, Package.swift, Gradle build or package.json is here. Use `canoa new` for a new project.",
    ))
}
fn gradle_group(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let rest = line
            .trim()
            .strip_prefix("group")?
            .trim_start()
            .strip_prefix('=')?
            .trim_start();
        let quote = rest.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
        let end = rest[1..].find(quote)? + 1;
        Some(rest[1..end].into())
    })
}
fn default_package(cwd: &Path) -> String {
    let mut name: String = cwd
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
        name.insert_str(0, "app");
    }
    // The project validator is the authority for Kotlin hard keywords.
    let candidate = format!("dev.example.{name}");
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        Arc::from(init_config(Target::Kotlin, "src", &candidate, "jvm")),
    );
    if !workspace.snapshot().project_diagnostics().is_empty() {
        name.push_str("_app");
    }
    format!("dev.example.{name}")
}

fn typescript_config(
    cwd: &Path,
    source: &str,
    seeded: Option<&str>,
    instructions: &mut Vec<(String, String)>,
) -> Result<Option<String>, Failure> {
    let Some(text) = read(cwd, "tsconfig.json")? else {
        return Ok(Some("tsconfig.json".into()));
    };
    let config = init_tsconfig(&text).map_err(|error| usage(format!("tsconfig.json: {error}")))?;
    let Some(references) = config.references else {
        return Ok(Some("tsconfig.json".into()));
    };
    let mut files = Vec::new();
    let mut pending = vec![cwd.join(source)];
    while let Some(dir) = pending.pop() {
        for (path, directory) in canoa_host::folder_entries(&dir)
            .map_err(host)?
            .unwrap_or_default()
        {
            if directory {
                if !matches!(
                    path.file_name().and_then(|s| s.to_str()),
                    Some("node_modules" | ".canoa")
                ) {
                    pending.push(path);
                }
            } else if matches!(
                path.extension().and_then(|s| s.to_str()),
                Some("ts" | "tsx" | "mts" | "cts" | "cn" | "canoa")
            ) {
                let generated = if matches!(
                    path.extension().and_then(|s| s.to_str()),
                    Some("cn" | "canoa")
                ) {
                    PathBuf::from(format!("{}.ts", path.to_string_lossy()))
                } else {
                    path
                };
                files.push(generated);
            }
        }
    }
    if let Some(extension) = seeded {
        files.extend([
            cwd.join(source).join(format!("main.{extension}.ts")),
            cwd.join(source).join(format!("greet.{extension}.ts")),
        ]);
    }
    for reference in references {
        let mut path = normalize(&cwd.join(&reference));
        if !reference.ends_with(".json") {
            path.push("tsconfig.json");
        }
        let Some(text) = canoa_host::read_text(&path).map_err(host)? else {
            continue;
        };
        let config =
            init_tsconfig(&text).map_err(|error| usage(format!("{}: {error}", path.display())))?;
        let paths = files
            .iter()
            .map(|file| relative(path.parent().unwrap_or(cwd), file))
            .collect::<Vec<_>>();
        if config.selects(&paths) {
            return Ok(Some(workspace_path(cwd, &path)));
        }
    }
    instructions.push(("tsconfig.json".into(), format!("No referenced configuration includes `{source}`. Add a referenced configuration that selects that source folder; TypeScript checking remains unavailable until one exists.\n")));
    Ok(None)
}
