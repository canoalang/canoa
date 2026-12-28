//! Canonical new-project files (CLI 4.13 and 12). Pure: no files or tools are opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewTemplate {
    Library,
    Swift,
    Kotlin,
    Web,
    Api,
    Workspace,
}
pub struct NewOptions {
    pub template: NewTemplate,
    pub name: String,
    pub extension: String,
    pub ios: bool,
    pub android: bool,
    pub version: String,
}
pub struct NewFile {
    pub path: Box<str>,
    pub bytes: Vec<u8>,
    pub executable: bool,
}
pub struct NewPlan {
    pub files: Vec<NewFile>,
    pub ios_name: Option<Box<str>>,
}

macro_rules! seed {
    ($path:literal) => {
        include_str!(concat!("../templates/", $path))
    };
}

pub fn new_project_name(raw: &str) -> String {
    let mut name: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    if name.is_empty() {
        return "app".into();
    }
    if !crate::project::is_package_name(&name)
        && (name.as_bytes()[0].is_ascii_digit()
            || name.starts_with('-')
            || !crate::project::is_package_name(&name[..name.len().min(64)]))
    {
        name = format!("app-{name}");
    }
    name.truncate(64);
    name
}
fn kotlin_tail(name: &str) -> String {
    let mut tail: String = name
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if tail.is_empty() || tail.as_bytes()[0].is_ascii_digit() {
        tail = format!("app{tail}");
    }
    if crate::project::kotlin_keyword(&tail) {
        tail.push_str("_app");
    }
    tail
}
fn ios_name(name: &str) -> String {
    let mut name = name.replace('-', "");
    if let Some(first) = name.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    if matches!(
        name.as_str(),
        "Swift"
            | "SwiftUI"
            | "AppCore"
            | "Foundation"
            | "Dispatch"
            | "Darwin"
            | "Combine"
            | "Observation"
    ) {
        name = format!("My{name}");
    }
    name
}
fn text(
    files: &mut Vec<NewFile>,
    path: impl Into<Box<str>>,
    value: impl AsRef<str>,
    executable: bool,
) {
    files.push(NewFile {
        path: path.into(),
        bytes: format!("{}\n", value.as_ref().trim_end_matches(['\r', '\n'])).into_bytes(),
        executable,
    });
}
fn package(text: &str, name: &str, version: &str) -> String {
    text.replace("<name>", name)
        .replace("my-app", name)
        .replace("\"canoa\": \"0.1.0\"", &format!("\"canoa\": \"{version}\""))
}
fn ignore(extra: &str) -> String {
    format!(
        "# Canoa: tool files, except the recorded API (MOD2)\n.canoa/*\n!.canoa/api/\nnode_modules/\n{extra}"
    )
}
fn common(files: &mut Vec<NewFile>, folder: &str, extension: &str, main: bool) {
    text(
        files,
        format!("{folder}/greet.{extension}"),
        seed!("common/greet.cn"),
        false,
    );
    if main {
        text(
            files,
            format!("{folder}/main.{extension}"),
            seed!("common/main.cn"),
            false,
        );
    }
}
pub fn new_project_plan(options: &NewOptions) -> Result<NewPlan, Box<str>> {
    if !crate::project::is_package_name(&options.name) {
        return Err("The project name is not a valid package name.".into());
    }
    if !matches!(options.extension.as_str(), "cn" | "canoa") {
        return Err("The source extension must be cn or canoa.".into());
    }
    if options.ios
        && !matches!(
            options.template,
            NewTemplate::Swift | NewTemplate::Workspace
        )
        || options.android
            && !matches!(
                options.template,
                NewTemplate::Kotlin | NewTemplate::Workspace
            )
    {
        return Err("Mobile options do not apply to this template.".into());
    }
    if options.version.is_empty()
        || !options
            .version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-'))
    {
        return Err("The compiler version is invalid.".into());
    }
    let mut files = Vec::new();
    let app = options.ios.then(|| ios_name(&options.name));
    if options.template == NewTemplate::Workspace {
        workspace(&mut files, options, app.as_deref());
    } else {
        member(
            &mut files,
            options.template,
            &options.name,
            options,
            app.as_deref(),
        );
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(NewPlan {
        files,
        ios_name: app.map(Into::into),
    })
}

fn seeds(template: NewTemplate) -> &'static [(&'static str, &'static str)] {
    match template {
        NewTemplate::Library => &[("package.json", seed!("library/package.json"))],
        NewTemplate::Web => &[
            ("package.json", seed!("web/package.json")),
            ("canoa.json", seed!("web/canoa.json")),
            ("vite.config.ts", seed!("web/vite.config.ts")),
            ("tsconfig.json", seed!("web/tsconfig.json")),
            ("index.html", seed!("web/index.html")),
            (".gitignore", seed!("web/.gitignore")),
            (".canoa/api/ts.txt", seed!("web/.canoa/api/ts.txt")),
            ("src/entry.ts", seed!("web/src/entry.ts")),
            ("src/main.cn", seed!("web/src/main.cn")),
            ("src/greet.cn", seed!("web/src/greet.cn")),
        ],
        NewTemplate::Api => &[
            ("canoa.json", seed!("api/canoa.json")),
            ("package.json", seed!("api/package.json")),
            // Cargo leaves a folder with a `Cargo.toml` out of the package of this crate.
            ("Cargo.toml", seed!("api/Cargo.toml.in")),
            ("build.rs", seed!("api/build.rs")),
            ("src/lib.rs", seed!("api/lib.rs")),
            ("src/main.rs", seed!("api/main.rs")),
            ("src/main.cn", seed!("api/main.cn")),
            ("src/greet.cn", seed!("api/../common/greet.cn")),
        ],
        NewTemplate::Swift => &[
            ("canoa.json", seed!("swift/canoa.json")),
            ("package.json", seed!("swift/package.json")),
            ("Package.swift", seed!("swift/Package.swift")),
            ("Sources/<name>/main.swift", seed!("swift/main.swift")),
            (
                "Tests/AppCoreTests/AppCoreTests.swift",
                seed!("swift/AppCoreTests.swift"),
            ),
            (
                "Sources/AppCore/canoa/main.cn",
                seed!("swift/../common/main.cn"),
            ),
            (
                "Sources/AppCore/canoa/greet.cn",
                seed!("swift/../common/greet.cn"),
            ),
        ],
        NewTemplate::Kotlin => &[
            ("canoa.json", seed!("kotlin/canoa.json")),
            ("package.json", seed!("kotlin/package.json")),
            ("build.gradle.kts", seed!("kotlin/build.gradle.kts")),
            ("settings.gradle.kts", seed!("kotlin/settings.gradle.kts")),
            (
                "gradle/wrapper/gradle-wrapper.properties",
                seed!("kotlin/gradle-wrapper.properties"),
            ),
            (
                "src/main/kotlin/dev/example/<tail>/Main.kt",
                seed!("kotlin/Main.kt"),
            ),
            (
                "src/test/kotlin/dev/example/<tail>/GreetTest.kt",
                seed!("kotlin/GreetTest.kt"),
            ),
            ("src/main/canoa/main.cn", seed!("kotlin/../common/main.cn")),
            (
                "src/main/canoa/greet.cn",
                seed!("kotlin/../common/greet.cn"),
            ),
        ],
        NewTemplate::Workspace => &[],
    }
}
fn member(
    files: &mut Vec<NewFile>,
    template: NewTemplate,
    name: &str,
    options: &NewOptions,
    app: Option<&str>,
) {
    let tail = kotlin_tail(name);
    let base = format!("dev.example.{tail}");
    for (path, value) in seeds(template) {
        let path = path.replace("<name>", name).replace("<tail>", &tail);
        let path = if path.ends_with(".cn") {
            format!("{}.{}", path.trim_end_matches(".cn"), options.extension)
        } else {
            path
        };
        let value = package(value, name, &options.version)
            .replace("<n>", &tail)
            .replace("dev.example.hello", &base)
            .replace("\"hello\"", &format!("\"{name}\""))
            .replace("name = \"api\"", &format!("name = \"{name}\""))
            .replace(
                "api::",
                &format!("{}::", canoa_emit_rust::module_path(name)),
            )
            .replace("\"main.cn\"", &format!("\"main.{}\"", options.extension))
            .replace(
                "\"./main.cn\"",
                &format!("\"./main.{}\"", options.extension),
            );
        text(files, path, value, false);
    }
    let extra = match template {
        NewTemplate::Api => "target/\n",
        NewTemplate::Swift if app.is_some() => {
            ".build/\n.swiftpm/\nSources/AppCore/Generated/\nxcuserdata/\n"
        }
        NewTemplate::Swift => ".build/\n.swiftpm/\nSources/AppCore/Generated/\n",
        NewTemplate::Kotlin if options.android => {
            ".gradle/\n.kotlin/\nbuild/\nandroid/build/\nlocal.properties\n"
        }
        NewTemplate::Kotlin => ".gradle/\n.kotlin/\nbuild/\n",
        _ => "",
    };
    if template != NewTemplate::Web {
        text(files, ".gitignore", ignore(extra), false);
    }
    if template == NewTemplate::Library {
        text(
            files,
            "canoa.json",
            format!(
                "{{\n  \"name\": \"{name}\",\n  \"src\": \"src\",\n  \"targets\": {{\n    \"ts\": {{ \"platform\": \"node\" }},\n    \"rust\": {{}},\n    \"swift\": {{ \"module\": \"AppCore\" }},\n    \"kotlin\": {{ \"package\": \"{base}\", \"platform\": \"jvm\" }}\n  }}\n}}"
            ),
            false,
        );
        common(files, "src", &options.extension, false);
    }
    if template == NewTemplate::Swift
        && let Some(app) = app
    {
        text(
            files,
            format!("App/{app}App.swift"),
            seed!("swift/App.swift").replace("HelloApp", &format!("{app}App")),
            false,
        );
        text(
            files,
            "App/ContentView.swift",
            seed!("swift/ContentView.swift"),
            false,
        );
        text(
            files,
            "App/canoa-xcode.sh",
            seed!("swift/canoa-xcode.sh"),
            true,
        );
    }
    if template == NewTemplate::Kotlin {
        kotlin(files, name, &tail, &base, options);
    }
}
fn kotlin(files: &mut Vec<NewFile>, name: &str, tail: &str, base: &str, options: &NewOptions) {
    for (path, bytes, executable) in [
        (
            "gradlew",
            include_bytes!("../templates/kotlin/gradlew").as_slice(),
            true,
        ),
        (
            "gradlew.bat",
            include_bytes!("../templates/kotlin/gradlew.bat").as_slice(),
            false,
        ),
        (
            "gradle/wrapper/gradle-wrapper.jar",
            include_bytes!("../templates/kotlin/gradle/wrapper/gradle-wrapper.jar").as_slice(),
            false,
        ),
    ] {
        files.push(NewFile {
            path: path.into(),
            bytes: bytes.to_vec(),
            executable,
        });
    }
    files.push(NewFile {
        path: "gradle/wrapper/LICENSE.txt".into(),
        bytes: include_bytes!("../templates/kotlin/WRAPPER-LICENSE.txt").to_vec(),
        executable: false,
    });
    if options.android {
        for file in files.iter_mut() {
            if file.path.as_ref() == "settings.gradle.kts" {
                file.bytes = seed!("kotlin/android-settings.gradle.kts")
                    .replace("<name>", name)
                    .into_bytes();
            } else if file.path.as_ref() == "build.gradle.kts" {
                let value = String::from_utf8(file.bytes.clone())
                    .expect("text seed")
                    .replace(
                        "plugins {\n    kotlin(\"jvm\") version \"2.4.10\"\n    application\n}",
                        seed!("kotlin/android-plugins.kts").trim_end(),
                    )
                    .replace("repositories { mavenCentral() }\n", "");
                file.bytes = value.into_bytes();
            } else if file.path.as_ref() == "package.json" {
                let value = String::from_utf8(file.bytes.clone())
                    .expect("text seed")
                    .replace(
                        "\"check\": \"canoa check --compile\"",
                        "\"check\": \"canoa check --compile\",\n    \"android\": \"./gradlew :android:assembleDebug\"",
                    );
                file.bytes = value.into_bytes();
            }
        }
        // The module has no Canoa file; git keeps its source folder by an empty file (§12.5).
        files.push(NewFile {
            path: "android/src/main/canoa/.gitkeep".into(),
            bytes: Vec::new(),
            executable: false,
        });
        for (path, value) in [
            (
                "gradle.properties",
                seed!("kotlin/android-gradle.properties"),
            ),
            (
                "android/build.gradle.kts",
                seed!("kotlin/android/build.gradle.kts"),
            ),
            ("android/canoa.json", seed!("kotlin/android/canoa.json")),
            (
                "android/src/main/AndroidManifest.xml",
                seed!("kotlin/android/AndroidManifest.xml"),
            ),
            (
                "android/src/main/kotlin/dev/example/<tail>/android/MainActivity.kt",
                seed!("kotlin/android/MainActivity.kt"),
            ),
        ] {
            let native = canoa_emit_kotlin::module_package(
                &format!("{name}/greet"),
                Some(&format!("{base}.android")),
            );
            let value = value
                .replace(
                    "import dev.example.hello.android.hello.greet.greet",
                    &format!("import {native}.greet"),
                )
                .replace("dev.example.hello", base)
                .replace("\"hello\"", &format!("\"{name}\""));
            text(files, path.replace("<tail>", tail), value, false);
        }
    }
}

fn workspace(files: &mut Vec<NewFile>, options: &NewOptions, app: Option<&str>) {
    text(
        files,
        "package.json",
        package(
            seed!("workspace/package.json"),
            &options.name,
            &options.version,
        ),
        false,
    );
    text(files, ".gitignore", ignore(""), false);
    for (folder, template) in [
        ("shared", NewTemplate::Library),
        ("web", NewTemplate::Web),
        ("api", NewTemplate::Api),
        ("swift", NewTemplate::Swift),
        ("kotlin", NewTemplate::Kotlin),
    ] {
        let mut member_files = Vec::new();
        member(
            &mut member_files,
            template,
            folder,
            options,
            if template == NewTemplate::Swift {
                app
            } else {
                None
            },
        );
        if folder != "shared" {
            // §12.7 replaces duplicate greeting modules with the public shared greeting.
            member_files.retain(|file| {
                !file
                    .path
                    .ends_with(&format!("/greet.{}", options.extension))
            });
            for file in &mut member_files {
                let Ok(mut value) = String::from_utf8(file.bytes.clone()) else {
                    continue;
                };
                if file.path.as_ref() == "canoa.json" {
                    value=value.replacen(&format!("\"name\": \"{folder}\","),&format!("\"name\": \"{folder}\",\n  \"dependencies\": {{ \"shared\": \"../shared\" }},"),1);
                }
                if file.path.ends_with(&format!("/main.{}", options.extension)) {
                    value = value.replace(
                        "import { greet } from \"./greet\"",
                        "import { greet } from \"shared/greet\"",
                    );
                    if template == NewTemplate::Web {
                        value = value
                            .replace(
                                "import { greeting } from \"./greet\"",
                                "import { greet } from \"shared/greet\"",
                            )
                            .replace("let clicks = 0\n\n", "")
                            .replace("    clicks += 1\n", "")
                            .replace("greeting(\"web\", clicks)", "greet(\"web\")");
                    }
                }
                if file.path.ends_with("/GreetTest.kt") {
                    let base = format!("dev.example.{}", kotlin_tail(folder));
                    let native = canoa_emit_kotlin::module_package("shared/greet", Some(&base));
                    value = value.replace(
                        &format!("import {base}.greet.greet"),
                        &format!("import {native}.greet"),
                    );
                }
                if file.path.ends_with("/MainActivity.kt") {
                    let base = format!("dev.example.{}.android", kotlin_tail(folder));
                    let original =
                        canoa_emit_kotlin::module_package(&format!("{folder}/greet"), Some(&base));
                    let native = canoa_emit_kotlin::module_package("shared/greet", Some(&base));
                    value = value.replace(
                        &format!("import {original}.greet"),
                        &format!("import {native}.greet"),
                    );
                }
                file.bytes = value.into_bytes();
            }
        }
        for mut file in member_files {
            file.path = format!("{folder}/{}", file.path).into();
            files.push(file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn options(template: NewTemplate) -> NewOptions {
        NewOptions {
            template,
            name: "hello".into(),
            extension: "cn".into(),
            ios: false,
            android: false,
            version: "0.1.0".into(),
        }
    }
    fn content<'a>(plan: &'a NewPlan, path: &str) -> &'a str {
        std::str::from_utf8(
            &plan
                .files
                .iter()
                .find(|f| f.path.as_ref() == path)
                .unwrap_or_else(|| panic!("missing {path}"))
                .bytes,
        )
        .unwrap()
    }
    #[test]
    fn complete_canonical_sets_are_deterministic_unique_and_terminated() {
        for (template, count) in [
            (NewTemplate::Library, 4),
            (NewTemplate::Web, 10),
            (NewTemplate::Api, 9),
            (NewTemplate::Swift, 8),
            (NewTemplate::Kotlin, 14),
            (NewTemplate::Workspace, 43),
        ] {
            let options = options(template);
            let plan = new_project_plan(&options).unwrap();
            assert_eq!(plan.files.len(), count, "{template:?}");
            let repeated = new_project_plan(&options).unwrap();
            for (n, file) in plan.files.iter().enumerate() {
                assert_eq!(file.path, repeated.files[n].path);
                assert_eq!(file.bytes, repeated.files[n].bytes);
                assert!(n == 0 || plan.files[n - 1].path < file.path);
                assert!(!file.path.starts_with('/') && !file.path.split('/').any(|p| p == ".."));
                if !file.path.ends_with(".jar") {
                    assert!(file.bytes.ends_with(b"\n"));
                    assert!(!file.bytes.ends_with(b"\n\n"));
                }
            }
        }
    }
    #[test]
    fn web_bytes_and_common_sources_follow_the_canonical_seeds() {
        let mut o = options(NewTemplate::Web);
        o.name = "my-app".into();
        let plan = new_project_plan(&o).unwrap();
        for (path, seed) in seeds(NewTemplate::Web) {
            assert_eq!(content(&plan, path), *seed);
        }
        let library = new_project_plan(&options(NewTemplate::Library)).unwrap();
        assert_eq!(content(&library, "src/greet.cn"), seed!("common/greet.cn"));
    }
    #[test]
    fn mobile_files_binary_wrapper_and_extension_placeholders_are_preserved() {
        let mut o = options(NewTemplate::Swift);
        o.ios = true;
        o.name = "swift".into();
        o.extension = "canoa".into();
        let plan = new_project_plan(&o).unwrap();
        assert_eq!(plan.files.len(), 11);
        assert_eq!(plan.ios_name.as_deref(), Some("MySwift"));
        assert!(content(&plan, "App/MySwiftApp.swift").contains("struct MySwiftApp"));
        assert!(
            plan.files
                .iter()
                .any(|f| f.path.as_ref() == "Sources/AppCore/canoa/main.canoa")
        );
        assert!(
            plan.files
                .iter()
                .find(|f| f.path.as_ref() == "App/canoa-xcode.sh")
                .unwrap()
                .executable
        );
        let mut native = options(NewTemplate::Kotlin);
        native.extension = "canoa".into();
        let native = new_project_plan(&native).unwrap();
        assert!(
            content(&native, "src/main/kotlin/dev/example/hello/Main.kt")
                .contains("import dev.example.hello.main.cnMain")
        );
        assert!(
            !content(&native, "src/main/kotlin/dev/example/hello/Main.kt").contains("canoaMain")
        );
        assert!(
            native
                .files
                .iter()
                .any(|file| file.path.as_ref() == "src/main/canoa/main.canoa")
        );
        let mut o = options(NewTemplate::Kotlin);
        o.android = true;
        o.name = "class".into();
        o.version = "1.2.3-preview.4".into();
        let plan = new_project_plan(&o).unwrap();
        assert_eq!(plan.files.len(), 20);
        assert!(content(&plan, "canoa.json").contains("dev.example.class_app"));
        assert!(content(&plan, "package.json").contains("\"canoa\": \"1.2.3-preview.4\""));
        // §12.5: the script `android`, the empty source folder of the module, and the memory of lint and R8.
        assert!(
            content(&plan, "package.json")
                .contains("\"android\": \"./gradlew :android:assembleDebug\"")
        );
        assert_eq!(content(&plan, "android/src/main/canoa/.gitkeep"), "");
        assert!(content(&plan, "gradle.properties").contains("-XX:MaxMetaspaceSize=1g"));
        assert!(content(&plan, "build.gradle.kts").contains("9.5.1"));
        assert!(!content(&plan, "build.gradle.kts").contains("repositories { mavenCentral() }"));
        assert!(content(&plan, "settings.gradle.kts").contains("include(\"android\")"));
        assert!(
            content(&plan, "gradle/wrapper/gradle-wrapper.properties")
                .contains("validateDistributionUrl=true")
        );
        assert_eq!(
            plan.files
                .iter()
                .find(|f| f.path.ends_with(".jar"))
                .unwrap()
                .bytes,
            include_bytes!("../templates/kotlin/gradle/wrapper/gradle-wrapper.jar")
        );
        assert!(
            plan.files
                .iter()
                .find(|f| f.path.as_ref() == "gradlew")
                .unwrap()
                .executable
        );
    }
    #[test]
    fn names_follow_package_and_mobile_identifier_rules() {
        for (raw, expected) in [
            ("123 app", "app-123-app"),
            ("std", "app-std"),
            ("self", "app-self"),
            ("CnExample", "app-CnExample"),
            ("cn-native", "app-cn-native"),
            ("cnNative", "app-cnNative"),
            ("my.app", "my-app"),
            ("", "app"),
        ] {
            assert_eq!(new_project_name(raw), expected);
        }
        assert_eq!(new_project_name(&"a".repeat(80)), "a".repeat(64));
        assert_eq!(kotlin_tail("CLASS"), "class_app");
        assert_eq!(ios_name("appCore"), "MyAppCore");
    }
    #[test]
    fn workspace_uses_shared_imports_without_reexports_or_duplicate_greetings() {
        let mut o = options(NewTemplate::Workspace);
        o.ios = true;
        o.android = true;
        o.name = "foundation".into();
        let plan = new_project_plan(&o).unwrap();
        assert_eq!(plan.files.len(), 52);
        assert_eq!(plan.ios_name.as_deref(), Some("MyFoundation"));
        assert_eq!(
            plan.files
                .iter()
                .filter(|f| f.path.ends_with("greet.cn"))
                .count(),
            1
        );
        assert!(
            content(&plan, "web/src/main.cn").contains("import { greet } from \"shared/greet\"")
        );
        assert!(content(&plan, "web/src/main.cn").contains("greet(\"web\")"));
        assert!(!content(&plan, "web/src/main.cn").contains("clicks"));
        assert!(
            content(
                &plan,
                "kotlin/src/test/kotlin/dev/example/kotlin/GreetTest.kt"
            )
            .contains("import dev.example.kotlin.shared.greet.greet")
        );
        assert!(
            content(
                &plan,
                "kotlin/android/src/main/kotlin/dev/example/kotlin/android/MainActivity.kt"
            )
            .contains("import dev.example.kotlin.android.shared.greet.greet")
        );
        assert!(
            plan.files
                .iter()
                .any(|f| f.path.as_ref() == "swift/App/MyFoundationApp.swift")
        );
    }
    #[test]
    fn workspace_native_greeting_imports_match_actual_emitted_public_heads() {
        use crate::{
            BuildOptions, EmitOptions, FactsMode, Files, Goal, Platform, Request, Severity, Target,
            Workspace,
        };
        let plan = new_project_plan(&options(NewTemplate::Workspace)).unwrap();
        for (folder, target) in [("swift", Target::Swift), ("kotlin", Target::Kotlin)] {
            let mut ws = Workspace::new(1);
            for file in &plan.files {
                let path = if let Some(path) = file.path.strip_prefix(&format!("{folder}/")) {
                    path.to_owned()
                } else if let Some(path) = file.path.strip_prefix("shared/") {
                    format!("deps/shared/{path}")
                } else {
                    continue;
                };
                if let Ok(value) = std::str::from_utf8(&file.bytes) {
                    ws.set_text(&path, value.replace("../shared", "deps/shared").into());
                }
            }
            let built = ws.snapshot().build(&Request {
                files: Files::All,
                goal: Goal::Emit {
                    target,
                    platform: Some(if target == Target::Kotlin {
                        Platform::Jvm
                    } else {
                        Platform::Linux
                    }),
                    emit: EmitOptions::default(),
                },
                options: BuildOptions {
                    debug: true,
                    ownership: true,
                    facts: FactsMode::Inferred,
                    probe: false,
                },
            });
            assert!(
                built
                    .diagnostics
                    .iter()
                    .all(|(_, d)| d.severity != Severity::Error),
                "{folder}: {:?}",
                built.diagnostics
            );
            if target == Target::Kotlin {
                assert!(built.outputs.iter().any(|f| {
                    f.text.contains("package dev.example.kotlin.shared.greet")
                        && f.text.contains("fun greet(")
                }));
            } else {
                assert!(built.outputs.iter().any(|f| f.text.contains("func greet(")));
            }
        }
    }
}
