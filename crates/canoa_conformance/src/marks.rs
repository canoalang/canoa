//! The `//~` marks of a `check` case (TEST2) and their comparison with the diagnostics.

/// One expected or reported diagnostic: the workspace path of the file, the line from 1, the code.
/// The column is not compared (TEST2).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Place {
    pub path: String,
    pub line: u32,
    pub code: String,
}

impl Place {
    /// `<file>:<line> <name>` of the report, with the name of the row in the code table.
    fn named(&self) -> String {
        let row = (canoa_base::CODES.iter()).find(|row| row.code.to_string() == self.code);
        let name = row.map_or(self.code.as_str(), |row| row.name);
        format!("{}:{} {name}", self.path, self.line)
    }
}

// spec gap: TEST2 shows one code after `//~`; a line that must get two diagnostics names both
// codes after one `//~`, separated by spaces.
/// The marks of one file: `//~ CN2017` at the end of a line names the code that the line must get.
pub fn marks(path: &str, text: &str) -> Result<Vec<Place>, String> {
    let mut found = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let Some((_, rest)) = line.split_once("//~") else {
            continue;
        };
        // A case of a lone CR ends its line with one.
        let rest = rest.strip_suffix('\r').unwrap_or(rest);
        let codes: Vec<&str> = match rest.strip_prefix(' ') {
            Some(names) => names.split(' ').collect(),
            None => Vec::new(),
        };
        if codes.is_empty() || codes.contains(&"") {
            return Err(format!(
                "{path}:{}: a mark is `//~` and names of codes, each after one space",
                i + 1
            ));
        }
        for code in codes {
            let resolved = canoa_base::CODES
                .iter()
                .find(|row| row.name == code || row.code.to_string() == code);
            if resolved.is_none() {
                return Err(format!(
                    "{path}:{}: `{code}` is not a code such as CN2001",
                    i + 1
                ));
            }
            found.push(Place {
                path: path.to_string(),
                line: i as u32 + 1,
                code: resolved.map_or_else(|| code.to_string(), |row| row.code.to_string()),
            });
        }
    }
    Ok(found)
}

/// `None` when every mark gets its diagnostic and no other diagnostic exists; else the lines that
/// say what is missing and what is extra. `reported` pairs each place with its message.
pub fn compare(mut expected: Vec<Place>, reported: &[(Place, String)]) -> Option<Vec<String>> {
    let mut extra = Vec::new();
    for (place, message) in reported {
        match expected.iter().position(|mark| mark == place) {
            Some(i) => {
                expected.remove(i);
            }
            None => extra.push(format!("unexpected {}: {message}", place.named())),
        }
    }
    let missing = expected
        .iter()
        .map(|mark| format!("missing {}", mark.named()));
    let lines: Vec<String> = missing.chain(extra).collect();
    (!lines.is_empty()).then_some(lines)
}

#[cfg(test)]
mod tests {
    use expect_test::expect;

    use super::*;

    fn place(path: &str, line: u32, code: &str) -> Place {
        Place {
            path: path.to_string(),
            line,
            code: code.to_string(),
        }
    }

    #[test]
    fn a_mark_names_its_line_and_codes() {
        let text =
            "export fn half(n: int): int {\n  return n / 2 //~ CN2017\n}\nx //~ CN2016 CN2018\n";
        expect![[r#"
            [
                Place {
                    path: "a.cn",
                    line: 2,
                    code: "CN2017",
                },
                Place {
                    path: "a.cn",
                    line: 4,
                    code: "CN2016",
                },
                Place {
                    path: "a.cn",
                    line: 4,
                    code: "CN2018",
                },
            ]
        "#]]
        .assert_debug_eq(&marks("a.cn", text).unwrap());
    }

    #[test]
    fn a_bad_mark_is_an_error() {
        let form = "a.cn:1: a mark is `//~` and names of codes, each after one space";
        for line in [
            "x //~",
            "x //~ ",
            "x //~CN2016",
            "x //~ CN2016  CN2018",
            "x //~ CN2016 ",
        ] {
            assert_eq!(marks("a.cn", line), Err(form.to_string()), "{line:?}");
        }
        assert_eq!(
            marks("a.cn", "\nx //~ BAD\n"),
            Err("a.cn:2: `BAD` is not a code such as CN2001".to_string())
        );
    }

    #[test]
    fn equal_places_pass() {
        let reported = [(
            place("a.cn", 2, "CN2017"),
            "`/` gives a `float`.".to_string(),
        )];
        assert_eq!(compare(vec![place("a.cn", 2, "CN2017")], &reported), None);
        assert_eq!(compare(Vec::new(), &[]), None);
    }

    #[test]
    fn a_difference_names_the_missing_and_the_extra() {
        let reported = [
            (
                place("a.cn", 2, "CN2016"),
                "Expected `int`, found `float`.".to_string(),
            ),
            (place("a.cn", 7, "CN2018"), "Start it as `0.0`.".to_string()),
        ];
        let expected = vec![
            place("a.cn", 2, "CN2017"),
            place("a.cn", 7, "CN2018"),
            place("a.cn", 7, "CN2018"),
        ];
        expect![[r#"
            Some(
                [
                    "missing a.cn:2 unknown-label",
                    "missing a.cn:7 break-outside-loop",
                    "unexpected a.cn:2 label-not-on-loop: Expected `int`, found `float`.",
                ],
            )
        "#]]
        .assert_debug_eq(&compare(expected, &reported));
    }
}
