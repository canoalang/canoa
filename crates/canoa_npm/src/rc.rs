//! The settings of `.npmrc` that choose a registry, sign in to it, and limit the age of a version.

use std::collections::BTreeMap;

pub const PUBLIC_REGISTRY: &str = "https://registry.npmjs.org/";

#[derive(Debug, Default)]
pub struct Rc {
    values: BTreeMap<String, String>,
    /// The packages of `min-release-age-exclude[]`.
    young: Vec<String>,
}

impl Rc {
    /// `texts` go from the weakest file to the strongest one. `variable` gives an environment variable.
    pub fn read(texts: &[&str], variable: impl Fn(&str) -> Option<String>) -> Self {
        let mut rc = Self::default();
        for text in texts {
            for line in text.lines().map(str::trim) {
                if line.is_empty() || line.starts_with([';', '#', '[']) {
                    continue;
                }
                let (key, value) = line.split_once('=').unwrap_or((line, "true"));
                let value = value.trim();
                let value = ['"', '\'']
                    .iter()
                    .find_map(|quote| value.strip_prefix(*quote)?.strip_suffix(*quote))
                    .unwrap_or(value);
                let (key, value) = (expand(key.trim(), &variable), expand(value, &variable));
                match key.strip_suffix("[]").unwrap_or(&key) {
                    "min-release-age-exclude" => {
                        rc.young
                            .extend(value.split(',').map(|name| name.trim().into()));
                    }
                    key => {
                        rc.values.insert(key.into(), value);
                    }
                }
            }
        }
        rc
    }

    /// The address of the registry of a package, with `/` at its end.
    pub fn registry(&self, package: &str) -> String {
        let scoped = package
            .split_once('/')
            .and_then(|(scope, _)| self.values.get(&format!("{scope}:registry")));
        let address = scoped
            .or_else(|| self.values.get("registry"))
            .map_or(PUBLIC_REGISTRY, String::as_str);
        format!("{}/", address.trim_end_matches('/'))
    }

    /// The value of the header `Authorization` for an address. The settings of a registry hold for the addresses
    /// under its own path, so no other host gets them.
    pub fn authorization(&self, address: &str) -> Option<String> {
        let (_, rest) = address.split_once("://")?;
        let mut path = rest.split(['?', '#']).next()?;
        while let Some((folder, _)) = path.rsplit_once('/') {
            let setting = |name: &str| {
                let value = self.values.get(&format!("//{folder}/:{name}"));
                value.filter(|value| !value.contains("${"))
            };
            if let Some(token) = setting("_authToken") {
                return Some(format!("Bearer {token}"));
            }
            if let Some(pair) = setting("_auth") {
                return Some(format!("Basic {pair}"));
            }
            if let (Some(user), Some(password)) = (setting("username"), setting("_password")) {
                let pair = [user.as_bytes(), b":", &decode(password)?].concat();
                return Some(format!("Basic {}", encode(&pair)));
            }
            path = folder;
        }
        None
    }

    /// The smallest age of a version, in days.
    pub fn min_release_age(&self) -> Result<Option<f64>, String> {
        if self.values.contains_key("before") {
            return Err(
                ".npmrc: `canoa install` does not know `before`. Use `min-release-age`.".into(),
            );
        }
        let Some(text) = self
            .values
            .get("min-release-age")
            .filter(|text| *text != "null")
        else {
            return Ok(None);
        };
        match text.parse::<f64>() {
            Ok(days) if days.is_finite() && days >= 0.0 => Ok((days > 0.0).then_some(days)),
            _ => Err(format!(
                ".npmrc: `min-release-age` is no number of days: `{text}`."
            )),
        }
    }

    pub fn is_exempt_from_age(&self, package: &str) -> bool {
        self.young
            .iter()
            .any(|pattern| match pattern.strip_suffix('*') {
                Some(start) => package.starts_with(start),
                None => pattern == package,
            })
    }
}

/// `${NAME}` is the variable. Without one the text stays as it is, and `${NAME?}` is empty.
fn expand(text: &str, variable: &impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("${") {
        let Some((name, tail)) = after.split_once('}') else {
            break;
        };
        out.push_str(before);
        match (variable(name.trim_end_matches('?')), name.ends_with('?')) {
            (Some(value), _) => out.push_str(&value),
            (None, true) => {}
            (None, false) => out.push_str(&format!("${{{name}}}")),
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Base64 with `=` at the end.
pub fn encode(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let bits = chunk
            .iter()
            .fold(0u32, |bits, byte| bits << 8 | u32::from(*byte))
            << (8 * (3 - chunk.len()));
        for i in 0..4 {
            out.push(if i <= chunk.len() {
                char::from(ALPHABET[(bits >> (18 - 6 * i)) as usize & 63])
            } else {
                '='
            });
        }
    }
    out
}

fn decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut bits, mut count) = (0u32, 0);
    for byte in text.trim_end_matches('=').bytes() {
        let value = ALPHABET.iter().position(|letter| *letter == byte)?;
        bits = bits << 6 | value as u32;
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rc(text: &str) -> Rc {
        Rc::read(&[text], |name| (name == "TOKEN").then(|| "t0".into()))
    }

    #[test]
    fn a_scope_has_its_own_registry_and_the_project_wins() {
        let rc = Rc::read(
            &[
                "registry=https://user.example\n; a comment\n",
                "registry = \"https://project.example/npm/\"\n@acme:registry=https://acme.example\n",
            ],
            |_| None,
        );
        assert_eq!(rc.registry("react"), "https://project.example/npm/");
        assert_eq!(rc.registry("@acme/ui"), "https://acme.example/");
        assert_eq!(rc.registry("@other/ui"), "https://project.example/npm/");
        assert_eq!(Rc::default().registry("react"), PUBLIC_REGISTRY);
    }

    #[test]
    fn a_token_goes_only_to_the_addresses_under_its_path() {
        let rc = rc(
            "//a.example/npm/:_authToken=${TOKEN}\n//b.example:8080/:username=ada\n//b.example:8080/:_password=cGFzcw==\n",
        );
        let found = |address| rc.authorization(address);
        assert_eq!(
            found("https://a.example/npm/x").as_deref(),
            Some("Bearer t0")
        );
        assert_eq!(
            found("https://a.example/npm/x/-/x-1.0.0.tgz").as_deref(),
            Some("Bearer t0")
        );
        assert_eq!(
            found("http://b.example:8080/x").as_deref(),
            Some("Basic YWRhOnBhc3M=")
        );
        for other in [
            "https://a.example/other/x",
            "https://a.example.evil.example/npm/x",
            "https://evil.example/a.example/npm/x",
            "https://evil.example/?//a.example/npm/x",
            "https://b.example/x",
        ] {
            assert_eq!(found(other), None, "{other}");
        }
    }

    #[test]
    fn a_token_with_no_variable_is_no_token() {
        let rc = rc(
            "//a.example/:_authToken=${NONE}\n//b.example/:_authToken=${NONE?}x\nregistry=${NONE}\n",
        );
        assert_eq!(rc.authorization("https://a.example/x"), None);
        assert_eq!(
            rc.authorization("https://b.example/x").as_deref(),
            Some("Bearer x")
        );
        assert_eq!(rc.registry("a"), "${NONE}/");
    }

    #[test]
    fn the_age_is_a_number_of_days() {
        assert_eq!(rc("min-release-age=3").min_release_age(), Ok(Some(3.0)));
        assert_eq!(rc("min-release-age=0").min_release_age(), Ok(None));
        assert!(rc("min-release-age=soon").min_release_age().is_err());
        assert!(rc("before=2026-01-01").min_release_age().is_err());
        let rc = rc("min-release-age-exclude[]=canoa\nmin-release-age-exclude[]=@canoa/*\n");
        assert!(rc.is_exempt_from_age("canoa") && rc.is_exempt_from_age("@canoa/cli-linux-x64"));
        assert!(!rc.is_exempt_from_age("canoa-x"));
    }

    #[test]
    fn base64_works_in_both_directions() {
        for text in ["", "a", "ab", "abc", "abcd"] {
            assert_eq!(decode(&encode(text.as_bytes())).unwrap(), text.as_bytes());
        }
        assert_eq!(decode("%"), None);
    }
}
