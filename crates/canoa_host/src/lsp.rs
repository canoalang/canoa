//! Standard streams stay at the host boundary.
use std::io::{self, BufRead, Error, ErrorKind, Read, Write};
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

/// Reads one bounded `Content-Length` frame. `None` at the end of the input. The text need not be JSON.
pub fn read_frame(reader: &mut dyn BufRead) -> io::Result<Option<String>> {
    let mut length = None;
    let mut header = 0;
    let mut line = String::new();
    loop {
        line.clear();
        let count = (&mut *reader).take(8193).read_line(&mut line)?;
        if count == 0 {
            return if header == 0 {
                Ok(None)
            } else {
                Err(Error::new(
                    ErrorKind::UnexpectedEof,
                    "Truncated frame header",
                ))
            };
        }
        header += count;
        if header > 8192 {
            return Err(Error::new(ErrorKind::InvalidData, "Frame header too large"));
        }
        if line == "\r\n" {
            break;
        }
        let Some((name, value)) = line.trim_end_matches("\r\n").split_once(':') else {
            return Err(Error::new(ErrorKind::InvalidData, "Invalid frame header"));
        };
        if name.eq_ignore_ascii_case("Content-Length") {
            if length.is_some() {
                return Err(Error::new(
                    ErrorKind::InvalidData,
                    "Duplicate Content-Length",
                ));
            }
            length = Some(
                value
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| Error::new(ErrorKind::InvalidData, "Invalid Content-Length"))?,
            );
        }
    }
    let length = length
        .filter(|length| *length <= 16 * 1024 * 1024)
        .ok_or_else(|| {
            Error::new(
                ErrorKind::InvalidData,
                "Missing or oversized Content-Length",
            )
        })?;
    let mut bytes = vec![0; length];
    reader.read_exact(&mut bytes)?;
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|error| Error::new(ErrorKind::InvalidData, error))
}
/// Writes `body` as one `Content-Length` frame.
pub fn write_frame(writer: &mut dyn Write, body: &[u8]) -> io::Result<()> {
    write!(writer, "Content-Length: {}\r\n\r\n", body.len())?;
    writer.write_all(body)?;
    writer.flush()
}
