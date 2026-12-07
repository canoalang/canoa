//! The ten declaration files of `language/prelude-and-std.md`, section 2.1 (CD-prelude-1).

// spec gap: the table of section 2.1 names the files `prelude/core.canoa` to `std/http.canoa` "under
// `crates/canoa_check/prelude/`". They live at `crates/canoa_check/prelude/<name>`, so the folder holds
// `prelude/` and `std/`, and the workspace path of each is `canoa:<name>` (architecture, section 5.1, rule 4).
static FILES: [(&str, &str); 10] = [
    (
        "canoa:prelude/core.canoa",
        include_str!("../prelude/prelude/core.canoa"),
    ),
    (
        "canoa:prelude/numbers.canoa",
        include_str!("../prelude/prelude/numbers.canoa"),
    ),
    (
        "canoa:prelude/text.canoa",
        include_str!("../prelude/prelude/text.canoa"),
    ),
    (
        "canoa:prelude/collections.canoa",
        include_str!("../prelude/prelude/collections.canoa"),
    ),
    (
        "canoa:std/json.canoa",
        include_str!("../prelude/std/json.canoa"),
    ),
    (
        "canoa:std/time.canoa",
        include_str!("../prelude/std/time.canoa"),
    ),
    (
        "canoa:std/env.canoa",
        include_str!("../prelude/std/env.canoa"),
    ),
    (
        "canoa:std/process.canoa",
        include_str!("../prelude/std/process.canoa"),
    ),
    (
        "canoa:std/html.canoa",
        include_str!("../prelude/std/html.canoa"),
    ),
    (
        "canoa:std/http.canoa",
        include_str!("../prelude/std/http.canoa"),
    ),
];

/// The ten declaration files of `language/prelude-and-std.md`, section 2.1: (path, text), in the order of their file ids.
pub fn declaration_files() -> &'static [(&'static str, &'static str); 10] {
    &FILES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_file_starts_with_its_own_name() {
        for (path, text) in declaration_files() {
            let name = path
                .strip_prefix("canoa:")
                .expect("a path of a declaration file");
            assert!(text.starts_with(&format!("// {name}: ")), "{path}");
        }
    }
}
