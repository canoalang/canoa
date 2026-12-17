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
            return std::fs::canonicalize(manifest)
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

pub(super) fn find(root: &Path) -> Result<Compiler, String> {
    let package_dir =
        package(root, "typescript").ok_or("the project has no `typescript` package")?;
    let metadata = crate::read_text(&package_dir.join("package.json"))
        .map_err(|e| e.to_string())?
        .ok_or("the TypeScript package manifest disappeared")?;
    let version = canoa_project::npm_package_version(&metadata)?;
    let major = version
        .split('.')
        .next()
        .and_then(|v| v.parse::<u16>().ok())
        .ok_or("the TypeScript package has an invalid version")?;
    if major >= 7 {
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
        let native = package(&package_dir, &name)
            .ok_or_else(|| format!("`typescript` `{version}` needs the package `{name}`"))?;
        let program = native.join(if cfg!(windows) {
            "lib/tsc.exe"
        } else {
            "lib/tsc"
        });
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
