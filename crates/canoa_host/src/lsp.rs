//! Standard streams stay at the host boundary.
use std::io::{self, BufRead, Write};
pub fn tool_log(message: &str) {
    let _ = writeln!(io::stderr().lock(), "{message}");
}
pub fn lsp_log(message: &str) {
    tool_log(&format!("Canoa language server: {message}"));
}
pub fn with_stdio<R>(run: impl FnOnce(&mut dyn BufRead, &mut dyn Write) -> R) -> R {
    let stdin = io::stdin();
    let stdout = io::stdout();
    run(&mut stdin.lock(), &mut stdout.lock())
}
