//! Long-lived compiler service for Vite and Bun. It runs no target tools.
use crate::{Server, load_workspace, session};
use canoa_base::{
    Configuration, Diagnostic, Encoding, FileId, LineIndex, Platform, Severity, Target,
};
use canoa_project::{
    BuildOptions, Built, EmitOptions, FactsMode, Files, Goal, Request, Snapshot, javascript,
    source_map,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
type Error = (i32, String);
type Key = (Platform, u8);
#[derive(Default)]
struct Pair {
    modules: BTreeMap<String, String>,
    runtime: Option<String>,
    panics: Vec<(FileId, Diagnostic)>,
}
struct Service {
    root: PathBuf,
    inputs: Server,
    pairs: BTreeMap<Key, Pair>,
    folder_error: Option<String>,
}
impl Service {
    fn new(root: PathBuf) -> Result<Self, String> {
        let inputs = Server {
            root: session::file_uri(&root),
            ..Server::default()
        };
        let mut service = Self {
            root,
            inputs,
            pairs: BTreeMap::new(),
            folder_error: None,
        };
        service.reload()?;
        let snapshot = service.inputs.workspace.snapshot();
        if service.folder_error.is_none()
            && !facts(&snapshot)
                .diagnostics
                .iter()
                .any(|(_, d)| d.severity == Severity::Error)
        {
            service.mirror();
        }
        Ok(service)
    }
    fn reload(&mut self) -> Result<(), String> {
        load_workspace(&mut self.inputs)?;
        self.folder_error = None;
        let snapshot = self.inputs.workspace.snapshot();
        if model_errors(&snapshot) {
            return Ok(());
        }
        let root_prefix = protocol_root(&self.root);
        for (index, package) in snapshot.project().packages.iter().enumerate() {
            for folder in [&package.dir, &package.source] {
                match canoa_host::canonical_path(&self.root.join(folder.as_ref())) {
                    Ok(Some(path)) if protocol_root(&path) != root_prefix => {
                        let package = if index == 0 && package.name.is_empty() {
                            "the root package".into()
                        } else {
                            format!("the package {}", package.name)
                        };
                        self.folder_error = Some(format!(
                            "canoa: the folder {} of {package} is on another drive or share than the project folder {}, so no relative import can join them. Move it to the drive or share of the project folder.",
                            protocol_path(&path),
                            protocol_path(&self.root)
                        ));
                        return Ok(());
                    }
                    Ok(_) => {}
                    Err(error) => canoa_host::tool_log(&error.to_string()),
                }
            }
        }
        Ok(())
    }
    fn handle(&mut self, method: &str, p: &Value) -> Result<Value, Error> {
        match method {
            "shutdown" => {
                params(p, &[], &[], true)?;
                return Ok(Value::Null);
            }
            "project" => params(p, &[], &[], false)?,
            "transform" => params(
                p,
                &["path", "platform", "mode"],
                &["path", "platform", "mode"],
                false,
            )?,
            "runtime" => params(p, &["platform", "mode"], &["platform", "mode"], false)?,
            "update" => params(p, &["path", "text"], &["path", "text"], false)?,
            _ => return Err((-32601, "Method not found".into())),
        }
        let snapshot = self.inputs.workspace.snapshot();
        let invalid = snapshot.project_diagnostics().iter().any(|(file, d)| {
            snapshot.path(*file) == "canoa.json" && (5000..5100).contains(&d.code.0)
        });
        if !invalid
            && !snapshot
                .project()
                .targets
                .iter()
                .any(|t| t.target == Target::Ts)
        {
            return Err((
                -32002,
                "canoa: the project has no TypeScript target.".into(),
            ));
        }
        if method == "update" {
            return self.update(p);
        }
        if let Some(error) = &self.folder_error {
            return Err((-32003, error.clone()));
        }
        if method == "project" {
            return Ok(self.project());
        }
        if model_errors(&snapshot) {
            return Err(project_error());
        }
        let key = key(p)?;
        if !self.pairs.contains_key(&key) {
            let built = emit(&snapshot, Files::All, key, true);
            self.keep_pair(&snapshot, key, &built);
        }
        if method == "runtime" {
            return self.pairs[&key]
                .runtime
                .as_ref()
                .map(|code| json!({"code":code}))
                .ok_or_else(project_error);
        }
        let path = path(p)?;
        let relative = session::relative(Path::new(&protocol_path(&self.root)), &path);
        let file = snapshot
            .file(&relative)
            .filter(|file| snapshot.source_files().contains(file))
            .ok_or_else(|| {
                (
                    -32602,
                    format!(
                        "transform: {} is not a source file of the build unit.",
                        protocol_path(&path)
                    ),
                )
            })?;
        let built = emit(&snapshot, Files::One(file), key, true);
        let mut diagnostics: Vec<_> = built
            .diagnostics
            .iter()
            .filter(|(id, _)| *id == file || snapshot.path(*id).ends_with("canoa.json"))
            .cloned()
            .collect();
        for diagnostic in &self.pairs[&key].panics {
            if !diagnostics.contains(diagnostic) {
                diagnostics.push(diagnostic.clone());
            }
        }
        snapshot.sort_diagnostics(&mut diagnostics);
        let output = built
            .outputs
            .iter()
            .find(|output| built.output_sources.get(&output.path) == Some(&file));
        let (code, map) = if diagnostics
            .iter()
            .any(|(_, d)| d.severity == Severity::Error)
        {
            (Value::Null, Value::Null)
        } else if let Some(output) = output {
            let code = javascript(output);
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("source.cn");
            let map = serde_json::from_str(&source_map(output, &code, &snapshot.text(file), name))
                .map_err(|error| (-32603, error.to_string()))?;
            (json!(code), map)
        } else {
            (Value::Null, Value::Null)
        };
        Ok(
            json!({"code":code,"map":map,"diagnostics":diagnostics_json(&snapshot,&diagnostics,&self.root)}),
        )
    }
    fn project(&mut self) -> Value {
        let snapshot = self.inputs.workspace.snapshot();
        let built = facts(&snapshot);
        let errors: Vec<_> = built
            .diagnostics
            .into_iter()
            .filter(|(_, d)| d.severity == Severity::Error)
            .collect();
        let invalid = model_errors(&snapshot);
        let project = snapshot.project();
        let mut packages: Vec<_> = project.packages.iter().enumerate().collect();
        if packages.len() > 1 {
            packages[1..].sort_by(|(_, a), (_, b)| a.name.cmp(&b.name));
        }
        let root_name = snapshot
            .file("canoa.json")
            .and_then(|file| canoa_project::written_project_name(&snapshot.text(file)));
        let packages = if invalid {
            Vec::new()
        } else {
            packages.into_iter().map(|(index,p)|json!({"name":if index==0 {root_name.as_ref().map_or(Value::Null,|name|json!(name))}else{json!(p.name)},"dir":protocol_path(&session::normalize(&self.root.join(p.dir.as_ref()))),"src":protocol_path(&session::normalize(&self.root.join(p.source.as_ref())))})).collect::<Vec<_>>()
        };
        let server = project
            .targets
            .iter()
            .find(|target| target.target == Target::Ts)
            .and_then(|target| {
                target
                    .platforms
                    .iter()
                    .find(|p| matches!(p, Platform::Node | Platform::Bun | Platform::Deno))
            })
            .copied()
            .unwrap_or(Platform::Node);
        let mut optimize = BTreeSet::new();
        if !invalid {
            for file in snapshot.source_files() {
                if let Some(hir) = snapshot.hir(*file) {
                    for import in &hir.summary.imports {
                        if let Some(spec) = import.spec.strip_prefix("ts:")
                            && spec != "global"
                            && !["node:", "bun:", ".", "/"]
                                .iter()
                                .any(|prefix| spec.starts_with(prefix))
                            && [true, false].iter().any(|debug| {
                                Configuration {
                                    target: Target::Ts,
                                    platform: Platform::Browser,
                                    debug: *debug,
                                }
                                .eval(&import.cfg)
                            })
                        {
                            optimize.insert(spec.to_string());
                        }
                    }
                }
            }
        }
        json!({"version":env!("CARGO_PKG_VERSION"),"root":protocol_path(&self.root),"packages":packages,"serverPlatform":if invalid{"node"}else{platform_name(server)},"optimize":optimize,"diagnostics":diagnostics_json(&snapshot,&errors,&self.root)})
    }
    fn keep_pair(&mut self, snapshot: &Snapshot, key: Key, built: &Built) {
        let before = self.pairs.remove(&key).unwrap_or_default();
        let runtime = built
            .outputs
            .iter()
            .find(|output| output.path.as_ref() == "cn_rt.ts")
            .map(javascript)
            .or(before.runtime);
        let modules = built
            .outputs
            .iter()
            .filter_map(|output| {
                let file = *built.output_sources.get(&output.path)?;
                snapshot.source_files().contains(&file).then(|| {
                    (
                        protocol_path(&session::normalize(&self.root.join(snapshot.path(file)))),
                        javascript(output),
                    )
                })
            })
            .collect();
        let panics = built
            .diagnostics
            .iter()
            .filter(|(file, d)| d.code.0 == 1 && snapshot.path(*file).ends_with("canoa.json"))
            .cloned()
            .collect();
        self.pairs.insert(
            key,
            Pair {
                modules,
                runtime,
                panics,
            },
        );
    }
    fn update(&mut self, p: &Value) -> Result<Value, Error> {
        let path = path(p)?;
        let relative = session::relative(Path::new(&protocol_path(&self.root)), &path);
        let snapshot = self.inputs.workspace.snapshot();
        let text = p["text"].as_str();
        let manifest = snapshot
            .project()
            .packages
            .iter()
            .map(|package| {
                if package.dir.is_empty() {
                    "canoa.json".into()
                } else {
                    format!("{}/canoa.json", package.dir)
                }
            })
            .any(|manifest| manifest == relative);
        if manifest {
            if let Some(text) = text {
                self.inputs.workspace.set_text(&relative, Arc::from(text));
            } else {
                self.inputs.workspace.remove(&relative);
            }
            self.inputs.open.insert(relative.clone(), 0);
            let loaded = self.reload();
            self.inputs.open.remove(&relative);
            loaded.map_err(|error| (-32603, error))?;
            if model_errors(&self.inputs.workspace.snapshot()) || self.folder_error.is_some() {
                return Ok(json!({"changed":[]}));
            }
        } else {
            if self.folder_error.is_some()
                || snapshot
                    .project_diagnostics()
                    .iter()
                    .any(|(_, d)| !matches!(d.code.0, 5102 | 5104))
            {
                return Ok(json!({"changed":[]}));
            }
            let source = relative.ends_with(".cn") || relative.ends_with(".canoa");
            let ignored = relative
                .split('/')
                .any(|part| matches!(part, "node_modules" | ".canoa"));
            let inside = snapshot.project().packages.iter().any(|package| {
                (package.source.is_empty() && !relative.starts_with("../"))
                    || relative == package.source.as_ref()
                    || relative
                        .strip_prefix(package.source.as_ref())
                        .is_some_and(|rest| rest.starts_with('/'))
            });
            if !source || ignored || !inside {
                return Ok(json!({"changed":[]}));
            }
            let existing = snapshot
                .file(&relative)
                .filter(|file| snapshot.source_files().contains(file));
            if (text.is_none() && existing.is_none())
                || text
                    .zip(existing)
                    .is_some_and(|(text, file)| snapshot.text(file).as_ref() == text)
            {
                return Ok(json!({"changed":[]}));
            }
            if let Some(text) = text {
                self.inputs.workspace.set_text(&relative, Arc::from(text));
            } else {
                self.inputs.workspace.remove(&relative);
            }
        }
        let snapshot = self.inputs.workspace.snapshot();
        let mut changed = BTreeSet::new();
        let keys: Vec<_> = self.pairs.keys().copied().collect();
        for key in keys {
            let built = emit(&snapshot, Files::All, key, true);
            let previous = self.pairs[&key].modules.clone();
            let previous_runtime = self.pairs[&key].runtime.clone();
            let previous_panics = self.pairs[&key].panics.clone();
            self.keep_pair(&snapshot, key, &built);
            let pair = &self.pairs[&key];
            for path in previous.keys().chain(pair.modules.keys()) {
                if previous.get(path) != pair.modules.get(path) {
                    changed.insert(path.clone());
                }
            }
            for (file, d) in &built.diagnostics {
                if d.severity == Severity::Error && snapshot.source_files().contains(file) {
                    changed.insert(protocol_path(&session::normalize(
                        &self.root.join(snapshot.path(*file)),
                    )));
                }
            }
            if previous_runtime != pair.runtime {
                changed.insert("virtual:canoa/runtime".into());
            }
            if previous_panics != pair.panics {
                changed.extend(snapshot.source_files().iter().map(|file| {
                    protocol_path(&session::normalize(&self.root.join(snapshot.path(*file))))
                }));
            }
        }
        self.mirror();
        Ok(json!({"changed":changed}))
    }
    fn mirror(&mut self) {
        let snapshot = self.inputs.workspace.snapshot();
        let Some(target) = snapshot
            .project()
            .targets
            .iter()
            .find(|target| target.target == Target::Ts)
        else {
            return;
        };
        let platform = target.platforms.first().copied().unwrap_or(Platform::Node);
        let built = emit(&snapshot, Files::All, (platform, 0), false);
        if built
            .diagnostics
            .iter()
            .any(|(_, d)| d.severity == Severity::Error)
        {
            return;
        }
        for error in canoa_host::apply_typescript_mirror(&self.root, &built.tool_files) {
            canoa_host::tool_log(&error.to_string());
        }
    }
}
fn emit(snapshot: &Snapshot, files: Files, key: Key, vite: bool) -> Built {
    snapshot.build(&Request {
        files,
        goal: Goal::Emit {
            target: Target::Ts,
            platform: Some(key.0),
            emit: EmitOptions {
                vite,
                ..EmitOptions::default()
            },
        },
        options: BuildOptions {
            debug: key.1 == 0,
            ownership: true,
            facts: FactsMode::Inferred,
            probe: false,
        },
    })
}
fn facts(snapshot: &Snapshot) -> Built {
    snapshot.build(&Request {
        files: Files::All,
        goal: Goal::Facts {
            recorded: Vec::new(),
        },
        options: BuildOptions {
            debug: true,
            ownership: true,
            facts: FactsMode::Inferred,
            probe: false,
        },
    })
}
fn model_errors(snapshot: &Snapshot) -> bool {
    snapshot
        .project_diagnostics()
        .iter()
        .any(|(_, d)| d.severity == Severity::Error)
}
fn project_error() -> Error {
    (
        -32001,
        "canoa: the project has errors. Run canoa check to see them.".into(),
    )
}
fn protocol_path(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    if let Some(share) = text.strip_prefix("//?/UNC/") {
        format!("//{share}")
    } else {
        text.strip_prefix("//?/").unwrap_or(&text).to_string()
    }
}
fn protocol_root(path: &Path) -> String {
    let path = protocol_path(path);
    if path.starts_with("//") {
        path.split('/').take(4).collect::<Vec<_>>().join("/")
    } else if path.as_bytes().get(1) == Some(&b':') {
        path[..2].to_ascii_uppercase()
    } else {
        "/".into()
    }
}
fn platform_name(platform: Platform) -> &'static str {
    match platform {
        Platform::Browser => "browser",
        Platform::Node => "node",
        Platform::Bun => "bun",
        Platform::Deno => "deno",
        _ => "node",
    }
}
fn path(p: &Value) -> Result<PathBuf, Error> {
    let path = p["path"]
        .as_str()
        .filter(|path| !path.contains(['\\', '\0']) && Path::new(path).is_absolute())
        .ok_or_else(|| (-32602, "path must be an absolute protocol path.".into()))?;
    Ok(session::normalize(Path::new(path)))
}
fn key(p: &Value) -> Result<Key, Error> {
    let platform = match p["platform"].as_str() {
        Some("browser") => Platform::Browser,
        Some("node") => Platform::Node,
        Some("bun") => Platform::Bun,
        Some("deno") => Platform::Deno,
        _ => {
            return Err((
                -32602,
                "platform must be browser, node, bun or deno.".into(),
            ));
        }
    };
    let mode = match p["mode"].as_str() {
        Some("debug") => 0,
        Some("release") => 1,
        _ => return Err((-32602, "mode must be debug or release.".into())),
    };
    Ok((platform, mode))
}
fn params(p: &Value, allowed: &[&str], required: &[&str], optional: bool) -> Result<(), Error> {
    if optional && p.is_null() {
        return Ok(());
    }
    let object = p
        .as_object()
        .ok_or_else(|| (-32602, "params must be an object.".into()))?;
    if object.keys().any(|name| !allowed.contains(&name.as_str()))
        || required.iter().any(|name| !object.contains_key(*name))
    {
        return Err((-32602, "Invalid params.".into()));
    }
    if allowed.contains(&"path") {
        path(p)?;
    }
    if allowed.contains(&"platform") {
        key(p)?;
    }
    if allowed.contains(&"text") && !p["text"].is_null() && !p["text"].is_string() {
        return Err((-32602, "text must be a string or null.".into()));
    }
    Ok(())
}
fn diagnostics_json(
    snapshot: &Snapshot,
    diagnostics: &[(FileId, Diagnostic)],
    root: &Path,
) -> Vec<Value> {
    diagnostics.iter().map(|(file,d)|{
        let text=snapshot.text(*file);let lines=LineIndex::new(&text);let start=lines.line_col(&text,d.span.start,Encoding::Utf16);let end=lines.line_col(&text,d.span.end,Encoding::Utf16);
        let labels:Vec<_>=d.labels.iter().filter(|label|!label.file.is_declaration()).map(|label|{let text=snapshot.text(label.file);let at=LineIndex::new(&text).line_col(&text,label.span.start,Encoding::Utf16);json!({"path":protocol_path(&session::normalize(&root.join(snapshot.path(label.file)))),"line":at.line+1,"column":at.col,"message":label.message})}).collect();
        json!({"code":d.code.to_string(),"severity":match d.severity{Severity::Error=>"error",Severity::Warning=>"warning",Severity::Hint=>"hint"},"path":protocol_path(&session::normalize(&root.join(snapshot.path(*file)))),"start":d.span.start,"end":d.span.end,"line":start.line+1,"column":start.col,"endLine":end.line+1,"endColumn":end.col,"message":d.message,"labels":labels,"notes":d.notes})
    }).collect()
}

pub fn run() -> u8 {
    std::panic::catch_unwind(|| {
        let root = match canoa_host::current_dir()
            .and_then(|path| canoa_host::canonical_path(&path).map(|real| real.unwrap_or(path)))
        {
            Ok(root) => root,
            Err(error) => {
                canoa_host::tool_log(&error.to_string());
                return 2;
            }
        };
        match canoa_host::path_exists(&root.join("canoa.json")) {
            Ok(true) => {}
            Ok(false) => {
                canoa_host::tool_log(&format!(
                    "canoa service: no canoa.json in {}.",
                    protocol_path(&root)
                ));
                return 2;
            }
            Err(error) => {
                canoa_host::tool_log(&error.to_string());
                return 2;
            }
        }
        let mut service = match Service::new(root) {
            Ok(service) => service,
            Err(error) => {
                canoa_host::tool_log(&error);
                return 3;
            }
        };
        canoa_host::with_stdio(|reader, writer| serve(&mut service, reader, writer))
    })
    .unwrap_or_else(|panic| {
        canoa_host::tool_log(&crate::panic_message(panic.as_ref()));
        3
    })
}
fn serve(
    service: &mut Service,
    reader: &mut dyn std::io::BufRead,
    writer: &mut dyn std::io::Write,
) -> u8 {
    loop {
        let input = match canoa_host::read_frame(reader) {
            Ok(Some(input)) => input,
            Ok(None) => return 1,
            Err(error) => {
                canoa_host::tool_log(&error.to_string());
                return 3;
            }
        };
        let parsed = serde_json::from_str::<Value>(&input);
        let mut finish = false;
        let response = match parsed {
            Err(_) => {
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}})
            }
            Ok(input) => {
                if input["jsonrpc"] == "2.0"
                    && input.get("method").is_none()
                    && (input.get("result").is_some() || input.get("error").is_some())
                {
                    continue;
                }
                if input["jsonrpc"] != "2.0"
                    || !input["method"].is_string()
                    || input
                        .get("id")
                        .is_some_and(|id| !id.is_string() && !id.is_number() && !id.is_null())
                {
                    json!({"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"Invalid request"}})
                } else {
                    let Some(id) = input.get("id") else {
                        continue;
                    };
                    let method = input["method"].as_str().unwrap_or("");
                    let result = if method == "update" {
                        service.handle(method, &input["params"])
                    } else {
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            service.handle(method, &input["params"])
                        }))
                        .unwrap_or_else(|panic| {
                            let message = crate::panic_message(panic.as_ref());
                            canoa_host::tool_log(&message);
                            Err((-32603, message))
                        })
                    };
                    match result {
                        Ok(result) => {
                            finish = method == "shutdown";
                            json!({"jsonrpc":"2.0","id":id,"result":result})
                        }
                        Err((code, message)) => {
                            json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
                        }
                    }
                }
            }
        };
        if let Err(error) = canoa_host::write_frame(writer, response.to_string().as_bytes()) {
            canoa_host::tool_log(&error.to_string());
            return 3;
        }
        if finish {
            return 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A path with no drive is not absolute on Windows.
    const ROOT: &str = if cfg!(windows) {
        "C:/project"
    } else {
        "/project"
    };
    fn service() -> Service {
        let mut inputs = Server {
            root: session::file_uri(Path::new(ROOT)),
            ..Server::default()
        };
        inputs.workspace.set_root_folder(ROOT);
        inputs.workspace.set_text(
            "canoa.json",
            Arc::from(
                r#"{"name":"test","src":"src","targets":{"ts":{"platform":"browser","out":"."}}}"#,
            ),
        );
        inputs.workspace.set_text(
            "src/greet.cn",
            Arc::from("export fn greet(name: string): string { return `hello ${name}` }"),
        );
        Service {
            root: ROOT.into(),
            inputs,
            pairs: BTreeMap::new(),
            folder_error: None,
        }
    }
    #[test]
    fn project_transform_and_runtime_are_real_compiler_outputs() {
        let mut service = service();
        let project = service.handle("project", &json!({})).unwrap();
        assert!(
            project["diagnostics"].as_array().unwrap().is_empty(),
            "{project}"
        );
        assert_eq!(project["packages"][0]["src"], format!("{ROOT}/src"));
        let result = service
            .handle(
                "transform",
                &json!({"path":format!("{ROOT}/src/greet.cn"),"platform":"browser","mode":"debug"}),
            )
            .unwrap();
        assert!(result["code"].as_str().unwrap().contains("function greet"));
        assert_eq!(result["map"]["sources"], json!(["greet.cn"]));
        assert!(result["diagnostics"].as_array().unwrap().is_empty());
        let runtime = service
            .handle("runtime", &json!({"platform":"browser","mode":"debug"}))
            .unwrap();
        assert!(
            runtime["code"]
                .as_str()
                .unwrap()
                .contains("function cn_print(text)")
        );
        service.inputs.workspace.set_text(
            "src/broken.cn",
            Arc::from("export fn bad(): int { return \"wrong\" }"),
        );
        let healthy = service
            .handle(
                "transform",
                &json!({"path":format!("{ROOT}/src/greet.cn"),"platform":"browser","mode":"debug"}),
            )
            .unwrap();
        assert!(healthy["code"].is_string(), "{healthy}");
        let broken = service
            .handle(
                "transform",
                &json!({"path":format!("{ROOT}/src/broken.cn"),"platform":"browser","mode":"debug"}),
            )
            .unwrap();
        assert!(broken["code"].is_null());
        assert!(!broken["diagnostics"].as_array().unwrap().is_empty());
    }
    #[test]
    fn schemas_reject_invalid_params_and_unknown_methods() {
        let mut service = service();
        for (method, p) in [
            ("project", json!({"extra":true})),
            ("runtime", json!({"platform":"ios","mode":"debug"})),
            (
                "transform",
                json!({"path":"relative.cn","platform":"browser","mode":"debug"}),
            ),
            (
                "update",
                json!({"path":format!("{ROOT}/src/greet.cn"),"text":1}),
            ),
        ] {
            assert_eq!(service.handle(method, &p).unwrap_err().0, -32602);
        }
        assert_eq!(
            service.handle("unknown", &Value::Null).unwrap_err().0,
            -32601
        );
        assert!(service.handle("shutdown", &Value::Null).unwrap().is_null());
    }
    #[test]
    fn frames_ignore_notifications_and_recover_after_bad_json() {
        let mut service = service();
        let mut wire = Vec::new();
        wire.extend_from_slice(b"Content-Length: 1\r\n\r\n{");
        for message in [
            json!({"jsonrpc":"2.0","method":"exit"}),
            json!({"jsonrpc":"2.0","id":2,"method":"project","params":{}}),
            json!({"jsonrpc":"2.0","id":3,"method":"shutdown"}),
        ] {
            canoa_host::write_frame(&mut wire, message.to_string().as_bytes()).unwrap();
        }
        let mut output = Vec::new();
        assert_eq!(serve(&mut service, &mut wire.as_slice(), &mut output), 0);
        let mut input = output.as_slice();
        let first: Value =
            serde_json::from_str(&canoa_host::read_frame(&mut input).unwrap().unwrap()).unwrap();
        assert_eq!(first["error"]["code"], -32700);
        for id in [2, 3] {
            let result: Value =
                serde_json::from_str(&canoa_host::read_frame(&mut input).unwrap().unwrap())
                    .unwrap();
            assert_eq!(result["id"], id);
        }
        assert!(canoa_host::read_frame(&mut input).unwrap().is_none());
    }
}
