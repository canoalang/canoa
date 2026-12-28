//! The settings of `.npmrc` that choose a registry, sign in to it, and limit the age of a version.

use std::collections::BTreeMap;

use crate::package::split_version;
use crate::workspace::{is_like, setting};

pub const PUBLIC_REGISTRY: &str = "https://registry.npmjs.org/";

#[derive(Debug, Default)]
pub struct Rc {
    values: BTreeMap<String, String>,
    /// The packages that can be younger: `name`, `@scope/*`, or `name@1.0.0 || 1.0.1`.
    young: Vec<String>,
    /// The smallest age of a version in a project of pnpm, in minutes.
    minutes: Option<String>,
}

/// pnpm 11 refuses a lockfile with a younger version when the project does not say another age.
const MINUTES_OF_PNPM: &str = "1440";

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
                let quoted = ['"', '\'']
                    .iter()
                    .find_map(|quote| value.strip_prefix(*quote)?.strip_suffix(*quote));
                let value = quoted.map_or_else(|| without_comment(value), String::from);
                let (key, value) = (expand(key.trim(), &variable), expand(&value, &variable));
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

    /// Adds what `pnpm-workspace.yaml` says about the age of a version. The settings of npm do not count then.
    pub fn add_pnpm(&mut self, workspace: &str) {
        let minutes = setting(workspace, "minimumReleaseAge").pop();
        self.minutes = Some(minutes.unwrap_or(MINUTES_OF_PNPM.into()));
        self.young = setting(workspace, "minimumReleaseAgeExclude");
    }

    /// `legacy-peer-deps`: peer dependencies are the work of the user.
    pub fn has_legacy_peers(&self) -> bool {
        self.values
            .get("legacy-peer-deps")
            .is_some_and(|value| value == "true")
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
    /// under its own path, so no other host and no other path gets them. An address that everybody can read on its way
    /// gets them only when a registry of the settings is such an address.
    pub fn authorization(&self, address: &str) -> Option<String> {
        let (scheme, rest) = address.split_once("://")?;
        let mut path = rest.split(['?', '#']).next()?;
        // `..` leads out of the path, also in the spelling `%2e%2e`.
        let plain = path
            .to_ascii_lowercase()
            .replace("%2e", ".")
            .replace("%2f", "/");
        if plain
            .split(['/', '\\'])
            .any(|part| matches!(part, "." | ".."))
            || plain.contains("%5c")
        {
            return None;
        }
        let mut registries = (self.values.iter())
            .filter(|(key, _)| *key == "registry" || key.ends_with(":registry"))
            .map(|(_, value)| format!("{}/", value.trim_end_matches('/')));
        if scheme != "https" && !registries.any(|registry| address.starts_with(&registry)) {
            return None;
        }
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

    /// The smallest age of a version, in seconds.
    pub fn min_release_age(&self) -> Result<Option<f64>, String> {
        let (name, text, seconds) = match &self.minutes {
            Some(minutes) => (
                "pnpm-workspace.yaml: `minimumReleaseAge`",
                Some(minutes),
                60.0,
            ),
            None if self.values.contains_key("before") => {
                return Err(
                    ".npmrc: `canoa install` does not know `before`. Use `min-release-age`.".into(),
                );
            }
            None => (
                ".npmrc: `min-release-age`",
                self.values.get("min-release-age"),
                86400.0,
            ),
        };
        let Some(text) = text.filter(|text| *text != "null") else {
            return Ok(None);
        };
        match text.parse::<f64>() {
            Ok(age) if age.is_finite() && age >= 0.0 => Ok((age > 0.0).then_some(age * seconds)),
            _ => Err(format!("{name} is no number: `{text}`.")),
        }
    }

    pub fn is_exempt_from_age(&self, package: &str, version: &str) -> bool {
        self.young.iter().any(|pattern| {
            let (name, versions) = split_version(pattern);
            is_like(name, package)
                && (versions.is_empty() || versions.split("||").any(|one| one.trim() == version))
        })
    }
}

/// A value ends at `;` or `#`, except after `\`.
fn without_comment(value: &str) -> String {
    let mut out = String::new();
    let mut letters = value.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            ';' | '#' => break,
            '\\' => out.push(
                letters
                    .next_if(|next| matches!(next, ';' | '#' | '\\'))
                    .unwrap_or(letter),
            ),
            letter => out.push(letter),
        }
    }
    out.trim_end().into()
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
                "registry = \"https://project.example/npm/\"\n@acme:registry=https://acme.example ; ours\n\
                 legacy-peer-deps=true # why\n//acme.example/:_authToken=a\\#b\\c\n",
            ],
            |_| None,
        );
        assert!(rc.has_legacy_peers());
        let token = rc.authorization("https://acme.example/ui");
        assert_eq!(token.as_deref(), Some("Bearer a#b\\c"));
        assert_eq!(rc.registry("react"), "https://project.example/npm/");
        assert_eq!(rc.registry("@acme/ui"), "https://acme.example/");
        assert_eq!(rc.registry("@other/ui"), "https://project.example/npm/");
        assert_eq!(Rc::default().registry("react"), PUBLIC_REGISTRY);
    }

    #[test]
    fn a_token_goes_only_to_the_addresses_under_its_path() {
        let rc = rc(
            "@b:registry=http://b.example:8080\n//a.example/npm/:_authToken=${TOKEN}\n//b.example:8080/:username=ada\n//b.example:8080/:_password=cGFzcw==\n",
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
            "http://a.example/npm/x",
            "https://a.example/npm/../other/x",
            "https://a.example/npm/%2E%2e/other/x",
            "https://a.example/npm/..%2fother/x",
            "https://a.example/npm/..%5Cother/x",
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
    fn the_age_has_the_unit_of_its_tool() {
        assert_eq!(
            rc("min-release-age=3").min_release_age(),
            Ok(Some(259200.0))
        );
        assert_eq!(rc("min-release-age=0").min_release_age(), Ok(None));
        assert!(rc("min-release-age=soon").min_release_age().is_err());
        assert!(rc("before=2026-01-01").min_release_age().is_err());
        let mut rc = rc("min-release-age-exclude[]=canoa\nmin-release-age-exclude[]=@canoa/*\n");
        assert!(rc.is_exempt_from_age("canoa", "1.0.0"));
        assert!(rc.is_exempt_from_age("@canoa/cli-linux-x64", "1.0.0"));
        assert!(!rc.is_exempt_from_age("canoa-x", "1.0.0"));
        rc.add_pnpm("");
        assert_eq!(rc.min_release_age(), Ok(Some(86400.0)));
        rc.add_pnpm("minimumReleaseAge: 0\nminimumReleaseAgeExclude:\n  - 'a@1.0.0 || 1.1.0'\n");
        assert_eq!(rc.min_release_age(), Ok(None));
        assert!(rc.is_exempt_from_age("a", "1.1.0") && !rc.is_exempt_from_age("a", "1.2.0"));
    }

    #[test]
    fn base64_works_in_both_directions() {
        for text in ["", "a", "ab", "abc", "abcd"] {
            assert_eq!(decode(&encode(text.as_bytes())).unwrap(), text.as_bytes());
        }
        assert_eq!(decode("%"), None);
    }
}
