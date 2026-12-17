use zed::settings::LspSettings;
use zed_extension_api::{self as zed, LanguageServerId, Result};

struct CanoaExtension;

impl zed::Extension for CanoaExtension {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        language_server_id: &LanguageServerId,
        worktree: &zed::Worktree,
    ) -> Result<zed::Command> {
        let binary = LspSettings::for_worktree(language_server_id.as_ref(), worktree)?.binary;
        let env = worktree.shell_env();
        let command = if let Some((_, path)) = env
            .iter()
            .find(|(key, value)| key == "CANOA_BINARY" && !value.is_empty())
        {
            worktree
                .which(path)
                .ok_or_else(|| format!("CANOA_BINARY names `{path}`, which does not exist."))?
        } else if let Some(path) = binary.as_ref().and_then(|binary| binary.path.clone()) {
            path
        } else {
            find_canoa(worktree, &env)?
        };
        let args = binary
            .as_ref()
            .and_then(|binary| binary.arguments.clone())
            .unwrap_or_else(|| vec!["lsp".into()]);
        Ok(zed::Command { command, args, env })
    }
}

fn find_canoa(worktree: &zed::Worktree, env: &zed::EnvVars) -> Result<String> {
    let (os, arch) = zed::current_platform();
    let platform = match os {
        zed::Os::Mac => "darwin",
        zed::Os::Linux => "linux",
        zed::Os::Windows => "win32",
    };
    let arch = match arch {
        zed::Architecture::Aarch64 => "arm64",
        zed::Architecture::X8664 => "x64",
        zed::Architecture::X86 => "ia32",
    };
    let executable = if platform == "win32" {
        "canoa.exe"
    } else {
        "canoa"
    };
    let root = std::path::PathBuf::from(worktree.root_path());
    for folder in root.ancestors() {
        let package = folder.join("node_modules/canoa");
        // Worktree reads reject absolute and parent paths. Probe through a native
        // process so ancestor npm packages can be found without starting Node.
        let probe = if platform == "win32" {
            zed::process::Command::new("cmd.exe").args([
                "/d",
                "/s",
                "/c",
                &format!(
                    "if exist \"{}\" (exit /b 0) else (exit /b 1)",
                    package.join("package.json").display()
                ),
            ])
        } else {
            zed::process::Command::new("test").args(["-d", &package.to_string_lossy()])
        };
        if probe.envs(env.clone()).output()?.status != Some(0) {
            continue;
        }
        let resolve = if platform == "win32" {
            zed::process::Command::new("powershell.exe").args([
                "-NoProfile", "-NonInteractive", "-Command",
                "$item=Get-Item -LiteralPath $args[0]; if ($item.Target) {$item.Target} else {$item.FullName}",
                &package.to_string_lossy(),
            ])
        } else {
            zed::process::Command::new("sh").args([
                "-c",
                "cd \"$1\" && pwd -P",
                "sh",
                &package.to_string_lossy(),
            ])
        };
        let resolved = resolve.envs(env.clone()).output()?;
        if resolved.status != Some(0) {
            return Err("Cannot resolve the Canoa npm package path.".into());
        }
        let resolved = String::from_utf8(resolved.stdout)
            .map_err(|_| "Canoa npm package path is not UTF-8")?;
        let real = std::path::PathBuf::from(resolved.trim());
        let parent = real
            .parent()
            .ok_or("Canoa npm package has no parent folder")?;
        let name = format!("@canoa/cli-{platform}-{arch}");
        for suffix in if platform == "linux" {
            vec!["", "-musl"]
        } else {
            vec![""]
        } {
            let candidate = parent
                .join(format!("{name}{suffix}"))
                .join(executable)
                .to_string_lossy()
                .into_owned();
            if let Some(path) = worktree.which(&candidate) {
                return Ok(path);
            }
        }
        return Err(format!(
            "`{}` has no package {name}. Run `npm install`.",
            package.display()
        ));
    }
    if let Some(wrapper) = worktree.which("canoa") {
        let command = if platform == "win32" && wrapper.ends_with(".cmd") {
            zed::process::Command::new("cmd.exe").args([
                "/d",
                "/s",
                "/c",
                &format!("\"{wrapper}\" --exe-path"),
            ])
        } else {
            zed::process::Command::new(wrapper).arg("--exe-path")
        };
        let output = command.envs(env.clone()).output()?;
        if output.status == Some(0) {
            if let Some(path) = String::from_utf8_lossy(&output.stdout)
                .lines()
                .next()
                .filter(|path| !path.is_empty())
            {
                return Ok(path.to_string());
            }
        }
    }
    Err("Run `npm install`, or put canoa on PATH, or set CANOA_BINARY.".into())
}

zed::register_extension!(CanoaExtension);
