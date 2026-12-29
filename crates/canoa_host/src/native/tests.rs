use super::*;
use canoa_project::{ToolPlace, Workspace};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Project(PathBuf);
impl Project {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "canoa-native-check-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    fn snapshot(&self, root: &str) -> Arc<Snapshot> {
        let folder = self.0.join(root);
        let mut workspace = Workspace::new(1);
        for path in ["canoa.json", "canoa/api.cn", "canoa/obsolete.canoa"] {
            if let Ok(text) = std::fs::read_to_string(folder.join(path)) {
                workspace.set_text(path, Arc::from(text));
            }
        }
        workspace.snapshot()
    }
    fn rust(&self, output: bool) {
        self.write(
            "canoa.json",
            if output {
                r#"{"src":"canoa","targets":{"rust":{"out":"generated"}}}"#
            } else {
                r#"{"src":"canoa","targets":{"rust":{}}}"#
            },
        );
        self.write("canoa/api.cn", "export fn answer(): int { return 42 }\n");
        self.write("Cargo.toml","[workspace]\n[package]\nname = \"native-check\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
        self.write(
            "src/lib.rs",
            if output {
                "include!(\"../generated/cn_root.rs\");\n"
            } else {
                "pub fn native_value() -> i32 { 3 }\n"
            },
        );
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn available(name: &str) -> bool {
    let found = crate::run(Path::new(name), &["--version"], &std::env::temp_dir(), None)
        .is_ok_and(|run| run.status == Some(0));
    assert!(
        found || std::env::var_os("CANOA_NATIVE_CHECK_TESTS").is_none(),
        "native check gate requires {name}"
    );
    found
}
fn clean(result: &TypeScriptCheck) {
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
}

#[test]
fn compile_requires_every_configured_native_host_while_plain_check_does_not() {
    let project = Project::new();
    project.write("canoa.json",r#"{"src":"canoa","targets":{"rust":{},"swift":{"module":"Test"},"kotlin":{"package":"test","platform":"jvm"}}}"#);
    project.write("canoa/api.cn", "export fn answer(): int { return 42 }\n");
    let snapshot = project.snapshot("");
    clean(&check_native(&snapshot, &project.0, false).unwrap());
    let result = check_native(&snapshot, &project.0, true).unwrap();
    assert_eq!(result.diagnostics.len(), 3);
    for target in ["rust", "swift", "kotlin"] {
        assert!(
            result
                .diagnostics
                .iter()
                .any(|(_, diagnostic)| diagnostic.code.0 == 5201
                    && diagnostic.message.contains(&format!("`{target}`"))),
            "{:?}",
            result.diagnostics
        );
    }
    assert!(!project.0.join(".canoa").exists());
}

#[test]
fn rust_explicit_output_is_fresh_maps_native_errors_and_removes_stale_sources() {
    if !available("cargo") {
        return;
    }
    let project = Project::new();
    project.rust(true);
    project.write(
        "canoa/obsolete.canoa",
        "export fn obsolete(): int { return 0 }\n",
    );
    let source = "include!(\"../generated/cn_root.rs\");\npub fn broken() -> bool { 3 }\n";
    project.write("src/lib.rs", source);
    let result = check_native(&project.snapshot(""), &project.0, true).unwrap();
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert!(
        matches!(&result.diagnostics[0].0,ToolPlace::Native(path,text) if path.as_ref()=="src/lib.rs" && text.as_ref()==source)
    );
    assert_eq!(result.diagnostics[0].1.code.0, 4601);
    assert!(result.diagnostics[0].1.message.contains("E0308"));
    project.write(
        "src/lib.rs",
        "include!(\"../generated/cn_root.rs\");\npub fn good() -> bool { true }\n",
    );
    project.write("canoa/api.cn", "export fn answer(): int { return 43 }\n");
    clean(&check_native(&project.snapshot(""), &project.0, true).unwrap());
    let module = project.0.join("generated/api.cn.rs");
    assert!(std::fs::read_to_string(&module).unwrap().contains("43"));
    let modified = std::fs::metadata(&module).unwrap().modified().unwrap();
    clean(&check_native(&project.snapshot(""), &project.0, true).unwrap());
    assert_eq!(
        std::fs::metadata(&module).unwrap().modified().unwrap(),
        modified
    );
    let stale = project.0.join("generated/obsolete.cn.rs");
    assert!(stale.is_file());
    std::fs::remove_file(project.0.join("canoa/obsolete.canoa")).unwrap();
    clean(&check_native(&project.snapshot(""), &project.0, true).unwrap());
    assert!(!stale.exists());
}

#[test]
fn cargo_hook_owns_generation_and_dependency_errors_do_not_map_as_host_errors() {
    if !available("cargo") {
        return;
    }
    let project = Project::new();
    project.rust(false);
    project.write(
        "build.rs",
        "fn main() { std::fs::write(\"hook-ran\", \"yes\").unwrap(); }\n",
    );
    clean(&check_native(&project.snapshot(""), &project.0, true).unwrap());
    assert!(project.0.join("hook-ran").is_file());
    assert!(!project.0.join("generated").exists());
    assert!(!project.0.join(".canoa").exists());
    project.write(
        "dependency/Cargo.toml",
        "[package]\nname=\"broken-dependency\"\nversion=\"0.1.0\"\nedition=\"2024\"\n",
    );
    project.write("dependency/src/lib.rs", "pub fn broken() -> bool { 3 }\n");
    project.write("Cargo.toml","[workspace]\n[package]\nname=\"native-check\"\nversion=\"0.1.0\"\nedition=\"2024\"\n[dependencies]\nbroken-dependency={path=\"dependency\"}\n");
    let result = check_native(&project.snapshot(""), &project.0, true).unwrap();
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].1.code.0, 5201);
    assert!(!result.diagnostics[0].1.notes.is_empty());
}

#[cfg(not(windows))]
#[test]
fn swift_checks_fresh_sources_and_preserves_native_error_identity() {
    if !available("swift") {
        return;
    }
    let project = Project::new();
    project.write("canoa.json",r#"{"src":"canoa","targets":{"swift":{"module":"NativeCheck","out":"Sources/NativeCheck/Generated"}}}"#);
    project.write("canoa/api.cn", "export fn answer(): int { return 42 }\n");
    project.write("Package.swift","// swift-tools-version: 6.0\nimport PackageDescription\nlet package = Package(name: \"NativeCheck\", products: [.library(name: \"NativeCheck\", targets: [\"NativeCheck\"])], targets: [.target(name: \"NativeCheck\")])\n");
    let source = "func broken() -> Bool { 3 }\n";
    project.write("Sources/NativeCheck/Host.swift", source);
    let result = check_native(&project.snapshot(""), &project.0, true).unwrap();
    assert!(result.diagnostics.iter().any(|(place,diagnostic)|matches!(place,ToolPlace::Native(path,text) if path.as_ref()=="Sources/NativeCheck/Host.swift" && text.as_ref()==source) && diagnostic.code.0==4601),"{:?}",result.diagnostics);
    project.write(
        "Sources/NativeCheck/Host.swift",
        "func good() -> Bool { true }\n",
    );
    clean(&check_native(&project.snapshot(""), &project.0, true).unwrap());
    assert!(
        project
            .0
            .join("Sources/NativeCheck/Generated/api.cn.swift")
            .is_file()
    );
}

#[cfg(unix)]
#[test]
fn gradle_wrapper_selects_project_debug_task_and_owns_generated_sources() {
    use std::os::unix::fs::PermissionsExt;
    let project = Project::new();
    project.write("app/canoa.json",r#"{"src":"canoa","targets":{"kotlin":{"package":"app","platform":"android","out":"generated"}}}"#);
    project.write(
        "app/canoa/api.cn",
        "export fn answer(): int { return 42 }\n",
    );
    let source = "fun bad(): Boolean = 3\n";
    project.write("app/Host.kt", source);
    project.write("gradlew","#!/bin/sh\nprintf '%s\\n' \"$@\" > wrapper-args\nprintf 'e: file://%s/app/Host.kt:1:22 Wrong native type\\n' \"$PWD\"\nexit 1\n");
    std::fs::set_permissions(
        project.0.join("gradlew"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let root = project.0.join("app");
    let snapshot = project.snapshot("app");
    let result = check_native(&snapshot, &root, true).unwrap();
    assert_eq!(
        std::fs::read_to_string(project.0.join("wrapper-args")).unwrap(),
        ":app:compileDebugKotlin\n--console=plain\n"
    );
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert!(
        matches!(&result.diagnostics[0].0,ToolPlace::Native(path,text) if path.as_ref()=="Host.kt" && text.as_ref()==source)
    );
    assert_eq!(result.diagnostics[0].1.code.0, 4601);
    assert!(!root.join("generated").exists());
    assert!(!root.join(".canoa").exists());
    project.write(
        "gradlew",
        "#!/bin/sh\nprintf 'dependency download failed\\n'\nexit 1\n",
    );
    let result = check_native(&snapshot, &root, true).unwrap();
    assert_eq!(result.diagnostics[0].1.code.0, 5201);
    assert!(
        result.diagnostics[0]
            .1
            .notes
            .iter()
            .any(|note| note.contains("dependency download failed"))
    );
    std::fs::set_permissions(
        project.0.join("gradlew"),
        std::fs::Permissions::from_mode(0o644),
    )
    .unwrap();
    let result = check_native(&snapshot, &root, true).unwrap();
    assert_eq!(result.diagnostics[0].1.code.0, 5201);
    project.write(
        "canoa.json",
        r#"{"src":"canoa","targets":{"kotlin":{"package":"app","platform":"jvm"}}}"#,
    );
    project.write("canoa/api.cn", "export fn answer(): int { return 42 }\n");
    let snapshot = project.snapshot("");
    let target = &snapshot.project().targets[0];
    assert_eq!(
        invocation(&snapshot, &project.0, target).unwrap().args[0],
        ":compileKotlin"
    );
}

#[cfg(not(windows))]
#[test]
fn swift_manifest_failure_is_a_target_that_could_not_be_checked() {
    if !available("swift") {
        return;
    }
    let project = Project::new();
    project.write("canoa.json",r#"{"src":"canoa","targets":{"swift":{"module":"NativeCheck","out":"Sources/NativeCheck/Generated"}}}"#);
    project.write("canoa/api.cn", "export fn answer(): int { return 42 }\n");
    project.write(
        "Package.swift",
        "// swift-tools-version: 6.0\nimport PackageDescription\nlet package: Package = 42\n",
    );
    let result = check_native(&project.snapshot(""), &project.0, true).unwrap();
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].1.code.0, 5201);
}

/// `swift build` for macOS does not compile a branch for iOS, so a package that lists iOS has a second build.
#[cfg(target_os = "macos")]
#[test]
fn swift_checks_the_branches_for_ios() {
    let sdk = ["--sdk", "iphonesimulator", "--show-sdk-path"];
    let sdk = crate::run(Path::new("xcrun"), &sdk, &std::env::temp_dir(), None);
    if !available("swift") || !sdk.is_ok_and(|run| run.status == Some(0)) {
        return;
    }
    let project = Project::new();
    let manifest = |platforms: &str| {
        format!(
            "// swift-tools-version: 6.0\nimport PackageDescription\nlet package = Package(name: \"NativeCheck\", platforms: [{platforms}], targets: [.target(name: \"NativeCheck\"), .executableTarget(name: \"tool\")])\n"
        )
    };
    project.write("canoa.json",r#"{"src":"canoa","targets":{"swift":{"module":"NativeCheck","out":"Sources/NativeCheck/Generated"}}}"#);
    let source =
        "#if (swift && ios) {\n  export extern fn answer(): string { swift`missing()` }\n}\n";
    project.write("canoa/api.cn", source);
    project.write("Package.swift", &manifest(".macOS(.v15), .iOS(.v18)"));
    // An executable for macOS only is no part of the check for iOS.
    project.write(
        "Sources/tool/main.swift",
        "import AppKit\nprint(NSApplication.shared)\n",
    );
    let result = check_native(&project.snapshot(""), &project.0, true).unwrap();
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    let (place, diagnostic) = &result.diagnostics[0];
    assert!(matches!(place, ToolPlace::File(_)));
    assert_eq!(diagnostic.code.0, 4601);
    assert_eq!(
        diagnostic.span.start as usize,
        source.find("missing").unwrap()
    );
    assert_eq!(diagnostic.notes.first().unwrap(), "Reported by `swiftc`.");
    assert_eq!(
        diagnostic.notes.last().unwrap(),
        "Found in the build for iOS."
    );
    project.write("canoa/api.cn", &source.replace("missing()", "\"ios\""));
    clean(&check_native(&project.snapshot(""), &project.0, true).unwrap());
    // An error of both systems is there one time.
    project.write(
        "Sources/NativeCheck/Host.swift",
        "func broken() -> Bool { 3 }\n",
    );
    let result = check_native(&project.snapshot(""), &project.0, true).unwrap();
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    // Without iOS in the package, only the build for macOS runs.
    project.write("Sources/NativeCheck/Host.swift", "");
    project.write("canoa/api.cn", source);
    project.write("Package.swift", &manifest(".macOS(.v15)"));
    clean(&check_native(&project.snapshot(""), &project.0, true).unwrap());
}
