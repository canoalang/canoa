// Runs the Canoa compiler before Cargo compiles this crate (PRJ2).
// Written by `canoa new`; the file is yours.
use std::{env, fs, path::{Path, PathBuf}, process::Command};

fn main() {
    let dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("canoa");
    println!("cargo::rerun-if-env-changed=CANOA_BINARY");
    let mode = if env::var("PROFILE").as_deref() == Ok("release") { "--release" } else { "--debug" };
    let run = Command::new(canoa_binary(&dir))
        .args(["build", "--target", "rust", mode, "--message-format", "json", "--out-dir"])
        .arg(&out)
        .current_dir(&dir)
        .output()
        .unwrap_or_else(|e| panic!("canoa was not found ({e}). Run `npm install`, or put canoa on PATH, or set CANOA_BINARY."));
    for line in String::from_utf8_lossy(&run.stdout).lines() {
        if line.starts_with(r#"{"type":"input","#) {
            println!("cargo::rerun-if-changed={}", field(line, "path").unwrap());
        } else if let Some(text) = field(line, "rendered") {
            if line.contains(r#""severity":"warning""#) {
                println!("cargo::warning={}", text.lines().next().unwrap_or(""));
            } else {
                eprintln!("{text}");
            }
        }
    }
    if !run.status.success() {
        eprint!("{}", String::from_utf8_lossy(&run.stderr));
        std::process::exit(1);
    }
}

/// How a hook finds the compiler (PRJ5): CANOA_BINARY, then node_modules/canoa upwards, then PATH.
fn canoa_binary(dir: &Path) -> PathBuf {
    if let Some(path) = env::var_os("CANOA_BINARY").filter(|p| !p.is_empty()) {
        return path.into();
    }
    let os = match env::consts::OS { "macos" => "darwin", "windows" => "win32", os => os };
    let arch = match env::consts::ARCH { "x86_64" => "x64", "aarch64" => "arm64", arch => arch };
    let exe = if cfg!(windows) { "canoa.exe" } else { "canoa" };
    for folder in dir.ancestors() {
        if let Ok(real) = fs::canonicalize(folder.join("node_modules/canoa")) {
            let bin = real.parent().unwrap().join(format!("@canoa/cli-{os}-{arch}")).join(exe);
            assert!(bin.is_file(), "{} has no package @canoa/cli-{os}-{arch}. Run `npm install`.", real.display());
            return bin;
        }
    }
    exe.into()
}

/// The text of the string field `key` of one JSON line of canoa (TOOL5, the JSON form).
fn field(line: &str, key: &str) -> Option<String> {
    let start = line.find(&format!("\"{key}\":\""))? + key.len() + 4;
    let (mut text, mut chars) = (String::new(), line[start..].chars());
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(text),
            '\\' => match chars.next()? {
                'n' => text.push('\n'),
                't' => text.push('\t'),
                'r' => text.push('\r'),
                'u' => text.push(char::from_u32(u32::from_str_radix(&chars.by_ref().take(4).collect::<String>(), 16).ok()?)?),
                other => text.push(other),
            },
            c => text.push(c),
        }
    }
    None
}
