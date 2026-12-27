//! Scaffolding writes embedded bytes and prints next steps; it runs no tool.
use super::*;
use canoa_project::{NewOptions, NewTemplate, new_project_name, new_project_plan};

pub(super) fn execute(args: &Args, cwd: &Path, report: &mut Report) -> Result<(), Failure> {
    let Command::New {
        directory: Some(directory),
        template: Some(template),
        extension,
        ios,
        android,
    } = &args.command
    else {
        unreachable!("validated new arguments")
    };
    let clock = Stopwatch::start();
    let root = normalize(&cwd.join(directory));
    if canoa_host::folder_entries(&root)
        .map_err(host)?
        .is_some_and(|entries| !entries.is_empty())
    {
        return Err(Failure {
            kind: "host",
            message: format!(
                "`{}` is not empty. Choose a new folder.",
                directory.display()
            ),
        });
    }
    let name = new_project_name(&root.file_name().unwrap_or_default().to_string_lossy());
    let selected = match template.as_str() {
        "web" => NewTemplate::Web,
        "api" => NewTemplate::Api,
        "swift" => NewTemplate::Swift,
        "kotlin" => NewTemplate::Kotlin,
        "library" => NewTemplate::Library,
        "workspace" => NewTemplate::Workspace,
        _ => unreachable!("validated template"),
    };
    let plan = new_project_plan(&NewOptions {
        template: selected,
        name: name.clone(),
        extension: extension.clone(),
        version: env!("CARGO_PKG_VERSION").into(),
        ios: *ios,
        android: *android,
    })
    .map_err(|message| Failure {
        kind: "usage",
        message: message.into(),
    })?;
    report.written = canoa_host::write_new_project(&root, &plan.files).map_err(host)?;
    report.timings.push(("write".into(), clock.elapsed()));
    report.next_steps = next_steps(&name, template, directory, plan.ios_name.as_deref());
    Ok(())
}
fn host(error: HostError) -> Failure {
    Failure {
        kind: "host",
        message: error.to_string(),
    }
}

fn next_steps(name: &str, template: &str, directory: &Path, ios_name: Option<&str>) -> String {
    // The packages of a workspace need the npm of the workspace (TOOL14).
    let tool = if template == "workspace" {
        "npm"
    } else {
        "canoa"
    };
    let mut steps = format!(
        "Created {name} with the template {template}.\n\n  cd {}\n  {tool} install\n  npm run dev\n",
        directory.display()
    );
    if let Some(app) = ios_name {
        let package = if template == "workspace" {
            directory.join("swift")
        } else {
            directory.into()
        };
        let package = package
            .display()
            .to_string()
            .replace(std::path::MAIN_SEPARATOR, "/");
        let _ = write!(
            steps,
            "\nMake the Xcode project of the app:\n  1. In Xcode, create an iOS App project named {app}, with the interface SwiftUI, and save it in the folder {package}/App.\n  2. Move to the trash the files {app}App.swift and ContentView.swift that Xcode made.\n  3. Add the folder {package} as a local package, and the library AppCore to the app target.\n  4. Add the files {package}/App/{app}App.swift and {package}/App/ContentView.swift to the app target.\n  5. Add a Run Script phase, first in the list, with the text \"$SRCROOT/../canoa-xcode.sh\", and turn off \"Based on dependency analysis\".\n  6. Set ENABLE_USER_SCRIPT_SANDBOXING to NO for the app target.\n"
        );
    }
    steps
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn next_steps_keep_the_user_path_and_mobile_workspace_folder() {
        assert_eq!(
            next_steps("hello", "library", Path::new("./hello"), None),
            "Created hello with the template library.\n\n  cd ./hello\n  canoa install\n  npm run dev\n"
        );
        let steps = next_steps("swift", "workspace", Path::new("../swift"), Some("MySwift"));
        assert!(steps.contains("\n  npm install\n"));
        assert!(steps.contains("named MySwift"));
        assert!(steps.contains("../swift/swift/App/MySwiftApp.swift"));
        assert!(steps.contains("\"$SRCROOT/../canoa-xcode.sh\""));
    }
}
