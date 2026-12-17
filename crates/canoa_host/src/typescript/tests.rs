use super::*;
use canoa_project::{ToolPlace, Workspace};
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
    mpsc,
};
use std::time::Duration;

static NEXT: AtomicU64 = AtomicU64::new(0);
const MANIFEST_TEXT: &str = r#"{"src":"src","targets":{"ts":{"platform":"browser","out":"."}}}"#;
const SOURCE: &str = "export fn greet(name: string): string { return name }\n";

struct Project(PathBuf);
impl Project {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "canoa-native-types-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(path.join("src")).unwrap();
        let project = Self(path);
        project.write("canoa.json", MANIFEST_TEXT);
        project.write("src/api.cn", SOURCE);
        project.write("package.json", r#"{"type":"module"}"#);
        project
    }
    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    fn snapshot(&self) -> Arc<canoa_project::Snapshot> {
        let mut workspace = Workspace::new(1);
        for path in ["canoa.json", "src/api.cn", "src/stale.canoa"] {
            if let Ok(text) = std::fs::read_to_string(self.0.join(path)) {
                workspace.set_text(path, Arc::from(text));
            }
        }
        workspace.snapshot()
    }
    fn compiler(&self, alias: &str) -> bool {
        let modules =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/conformance/node_modules");
        let source = modules.join(alias);
        if !source.join("package.json").is_file() {
            assert!(
                std::env::var_os("CANOA_NATIVE_TS_TESTS").is_none(),
                "install the pinned native TypeScript compilers before running this gate"
            );
            return false;
        }
        let target = self.0.join("node_modules/typescript");
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        link_or_copy(&source, &target);
        // A copied native compiler package needs its platform binary beside it.
        let platform = match std::env::consts::OS {
            "macos" => "darwin",
            "windows" => "win32",
            value => value,
        };
        let arch = match std::env::consts::ARCH {
            "x86_64" => "x64",
            "aarch64" => "arm64",
            value => value,
        };
        let name = format!("@typescript/typescript-{platform}-{arch}");
        let binary = modules.join(&name);
        if alias == "tsc-newest" && binary.is_dir() {
            let target = self.0.join("node_modules").join(&name);
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            link_or_copy(&binary, &target);
        }
        true
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn link_or_copy(source: &Path, target: &Path) {
    #[cfg(unix)]
    if std::os::unix::fs::symlink(source, target).is_ok() {
        return;
    }
    #[cfg(windows)]
    if std::os::windows::fs::symlink_dir(source, target).is_ok() {
        return;
    }
    std::fs::create_dir_all(target).unwrap();
    for entry in std::fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let destination = target.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            link_or_copy(&entry.path(), &destination);
        } else {
            std::fs::copy(entry.path(), destination).unwrap();
        }
    }
}
fn clean(result: &TypeScriptCheck) {
    assert!(
        result.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        result.diagnostics
    );
}

#[test]
fn missing_compiler_reports_the_target_without_writing_scratch_files() {
    let project = Project::new();
    let snapshot = project.snapshot();
    for (strict, code) in [(false, 5202), (true, 5201)] {
        let result = check_typescript(&snapshot, &project.0, strict).unwrap();
        assert_eq!(result.diagnostics.len(), 1);
        let (place, diagnostic) = &result.diagnostics[0];
        assert_eq!(diagnostic.code.0, code);
        assert!(matches!(place,ToolPlace::File(file) if snapshot.path(*file)=="canoa.json"));
        assert!(diagnostic.message.contains("typescript"));
        assert!(!project.0.join(".canoa").exists());
    }
}

#[test]
fn real_compilers_map_native_errors_recover_and_preserve_unchanged_files() {
    for alias in ["tsc-oldest", "tsc-newest"] {
        let project = Project::new();
        if !project.compiler(alias) {
            continue;
        }
        let bad = "/* 🛶 café */ export const nativeValue: string = 42;\n";
        project.write("src/native.ts", bad);
        project.write(
            "src/stale.canoa",
            "export fn obsolete(): int { return 3 }\n",
        );
        let snapshot = project.snapshot();
        let result = check_typescript(&snapshot, &project.0, true).unwrap();
        let errors: Vec<_> = result
            .diagnostics
            .iter()
            .filter(|(_, d)| d.code.0 != 5203)
            .collect();
        assert_eq!(errors.len(), 1, "{alias}: {:?}", result.diagnostics);
        let (place, diagnostic) = errors[0];
        assert_eq!(diagnostic.code.0, 4601, "{alias}: {diagnostic:?}");
        assert!(diagnostic.message.contains("TS2322"), "{diagnostic:?}");
        assert!(
            matches!(place,ToolPlace::Native(path,text) if path.as_ref()=="src/native.ts" && text.as_ref()==bad),
            "{place:?}"
        );
        assert_eq!(
            diagnostic.span.start as usize,
            bad.find("nativeValue").unwrap()
        );
        assert_eq!(diagnostic.span.end, diagnostic.span.start);
        assert!(bad[diagnostic.span.start as usize..].starts_with("nativeValue"));
        project.write(
            "src/native.ts",
            "export const nativeValue: string = \"fixed\";\n",
        );
        clean(&check_typescript(&snapshot, &project.0, true).unwrap());
        let copied = project.0.join(".canoa/check/ts/src/native.ts");
        let generated = project.0.join(".canoa/check/ts/src/api.cn.ts");
        let runtime = project.0.join(".canoa/check/ts/cn_rt.ts");
        let watched = [&copied, &generated, &runtime];
        let before: Vec<_> = watched
            .iter()
            .map(|path| {
                (
                    std::fs::metadata(path).unwrap().modified().unwrap(),
                    std::fs::read(path).unwrap(),
                )
            })
            .collect();
        clean(&check_typescript(&snapshot, &project.0, true).unwrap());
        for (path, (modified, bytes)) in watched.iter().zip(before) {
            assert_eq!(
                std::fs::metadata(path).unwrap().modified().unwrap(),
                modified,
                "{alias}: {} rewritten",
                path.display()
            );
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
        std::fs::remove_file(project.0.join("src/native.ts")).unwrap();
        let obsolete = project.0.join(".canoa/check/ts/src/stale.canoa.ts");
        assert!(obsolete.is_file());
        std::fs::remove_file(project.0.join("src/stale.canoa")).unwrap();
        clean(&check_typescript(&project.snapshot(), &project.0, true).unwrap());
        assert!(!copied.exists(), "{alias}: stale native copy survives");
        assert!(
            !obsolete.exists(),
            "{alias}: stale generated source survives"
        );
    }
}

#[test]
fn solution_jsonc_selects_referenced_config_and_preserves_native_exclusions() {
    for alias in ["tsc-oldest", "tsc-newest"] {
        let project = Project::new();
        if !project.compiler(alias) {
            continue;
        }
        project.write(
            "tsconfig.json",
            "{ // solution\n\"files\":[],\"references\":[{\"path\":\"./tsconfig.app.json\"}],}\n",
        );
        project.write("tsconfig.app.json",r#"{
          // Preserve the host's filtering and compiler options.
          "compilerOptions":{"target":"ES2024","module":"ESNext","moduleResolution":"Bundler","strict":true,"types":[]},
          "include":["src/**/*.ts"],"exclude":["src/**/*.test.ts"],
        }"#);
        project.write(
            "src/ignored.test.ts",
            "export const ignored: string = 42;\n",
        );
        project.write(
            "src/native.ts",
            "export const actual: string = \"works\";\n",
        );
        clean(&check_typescript(&project.snapshot(), &project.0, true).unwrap());
        let config =
            std::fs::read_to_string(project.0.join(".canoa/check/ts/tsconfig.json")).unwrap();
        assert!(config.contains("../../../tsconfig.app.json"), "{config}");
        assert!(config.contains("src/**/*.test.ts"), "{config}");
        assert!(
            project
                .0
                .join(".canoa/check/ts/src/ignored.test.ts")
                .is_file()
        );
    }
}

#[test]
fn check_folder_lock_serializes_concurrent_jobs() {
    let project = Project::new();
    let folder = project.0.join(".canoa/check/ts");
    let lock = lock_check_folder(&folder).unwrap();
    let (started, ready) = mpsc::channel();
    let (acquired, done) = mpsc::channel();
    let thread = std::thread::spawn(move || {
        started.send(()).unwrap();
        let second = lock_check_folder(&folder).unwrap();
        acquired.send(()).unwrap();
        drop(second);
    });
    ready.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(done.recv_timeout(Duration::from_millis(30)).is_err());
    drop(lock);
    done.recv_timeout(Duration::from_secs(2)).unwrap();
    thread.join().unwrap();
}

#[test]
fn standalone_project_checks_generated_modules_without_a_package_manifest() {
    for alias in ["tsc-oldest", "tsc-newest"] {
        let project = Project::new();
        if !project.compiler(alias) {
            continue;
        }
        std::fs::remove_file(project.0.join("package.json")).unwrap();
        clean(&check_typescript(&project.snapshot(), &project.0, true).unwrap());
        assert!(!project.0.join("package.json").exists());
    }
}

#[test]
fn referenced_config_patterns_keep_their_original_directory() {
    for alias in ["tsc-oldest", "tsc-newest"] {
        let project = Project::new();
        if !project.compiler(alias) {
            continue;
        }
        project.write(
            "tsconfig.json",
            r#"{"files":[],"references":[{"path":"./configs/app.json"}]}"#,
        );
        project.write("configs/app.json",r#"{"compilerOptions":{"target":"ES2024","module":"ESNext","moduleResolution":"Bundler","strict":true,"types":[]},"include":["../src/**/*.ts"],"exclude":["../src/**/*.test.ts"]}"#);
        project.write("src/native.ts", "export const actual: string = 42;\n");
        project.write(
            "src/ignored.test.ts",
            "export const ignored: string = 42;\n",
        );
        let result = check_typescript(&project.snapshot(), &project.0, true).unwrap();
        assert_eq!(
            result.diagnostics.len(),
            1,
            "{alias}: {:?}",
            result.diagnostics
        );
        assert!(
            matches!(&result.diagnostics[0].0,ToolPlace::Native(path,_) if path.as_ref()=="src/native.ts"),
            "{alias}: {:?}",
            result.diagnostics
        );
    }
}
