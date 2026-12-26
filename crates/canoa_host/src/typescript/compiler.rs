use crate::executable;
use std::path::{Path, PathBuf};

pub(super) struct Compiler {
    pub program: PathBuf,
    pub script: Option<PathBuf>,
    pub version: String,
}
fn package(start: &Path, name: &str) -> Option<PathBuf> {
    for dir in start.ancestors() {
        let folder = if dir.file_name().is_some_and(|name| name == "node_modules") {
            dir.join(name)
        } else {
            dir.join("node_modules").join(name)
        };
        let manifest = folder.join("package.json");
        if manifest.is_file() {
            return crate::tool_path(&manifest)
                .ok()
                .and_then(|p| p.parent().map(Path::to_path_buf));
        }
    }
    None
}
fn on_path(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for folder in std::env::split_paths(&paths) {
        let path = folder.join(if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.to_string()
        });
        if executable(&path) {
            return Some(path);
        }
    }
    None
}

/// The `typescript` package of the project: its folder and its version. `None` when there is none.
fn typescript(root: &Path) -> Option<Result<(PathBuf, String), String>> {
    let folder = package(root, "typescript")?;
    let version = (|| {
        let metadata = crate::read_text(&folder.join("package.json"))
            .map_err(|e| e.to_string())?
            .ok_or("the TypeScript package manifest disappeared")?;
        canoa_project::npm_package_version(&metadata)
    })();
    Some(version.map(|version| (folder, version)))
}

/// The native `tsc` of a `typescript` package from version 7.0: the name of the platform package, and its program when
/// the package is installed.
fn native(typescript: &Path) -> (String, Option<PathBuf>) {
    let system = match std::env::consts::OS {
        "macos" => "darwin",
        "windows" => "win32",
        other => other,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        other => other,
    };
    let name = format!("@typescript/typescript-{system}-{arch}");
    let program = package(typescript, &name).map(|folder| {
        folder.join(if cfg!(windows) {
            "lib/tsc.exe"
        } else {
            "lib/tsc"
        })
    });
    (name, program)
}

/// The folder of the `lib.*.d.ts` files: beside the native compiler from version 7.0.
pub(crate) fn lib_folder(root: &Path) -> Option<PathBuf> {
    let (folder, _) = typescript(root)?.ok()?;
    match native(&folder).1 {
        Some(program) => program.parent().map(Path::to_path_buf),
        None => Some(folder.join("lib")),
    }
}

/// The `typescript` package of a project, for the engine of the editor (`toolchain/editors-and-lsp.md`, section 4.2).
pub struct EditorTsc {
    pub version: String,
    /// From version 7.0: the native `tsc`, or the name of the platform package that is missing.
    pub program: Result<PathBuf, String>,
}

/// `None` when the project has no `typescript` package with a version.
pub fn editor_tsc(root: &Path) -> Option<EditorTsc> {
    let (folder, version) = typescript(root)?.ok()?;
    let (name, program) = native(&folder);
    Some(EditorTsc {
        version,
        program: program.filter(|path| executable(path)).ok_or(name),
    })
}

pub(super) fn find(root: &Path) -> Result<Compiler, String> {
    let (package_dir, version) =
        typescript(root).ok_or("the project has no `typescript` package")??;
    let major = version
        .split('.')
        .next()
        .and_then(|v| v.parse::<u16>().ok())
        .ok_or("the TypeScript package has an invalid version")?;
    if major >= 7 {
        let (name, program) = native(&package_dir);
        let program = program
            .ok_or_else(|| format!("`typescript` `{version}` needs the package `{name}`"))?;
        if !executable(&program) {
            return Err(format!(
                "`typescript` `{version}` has no executable in `{name}`"
            ));
        }
        Ok(Compiler {
            program,
            script: None,
            version,
        })
    } else {
        let program = on_path("node")
            .or_else(|| on_path("bun"))
            .ok_or_else(|| format!("`typescript` `{version}` needs `node` or `bun` on `PATH`"))?;
        let script = package_dir.join("bin/tsc");
        std::fs::File::open(&script)
            .map_err(|e| format!("cannot read {}: {e}", script.display()))?;
        Ok(Compiler {
            program,
            script: Some(script),
            version,
        })
    }
}
