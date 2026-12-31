//! Server functions (proposal B-06): a `server fn` lives on one backend. This pass runs on the text
//! of a module before the compiler reads it. For a build unit it keeps or drops the body of each
//! `server fn` and writes the calls of the transport module (`expose`, `invoke`, `local`).
//!
//! The pass never adds or removes a line before the end of the file, so a diagnostic of the compiler
//! names the line of the source. What it adds stands after the last line.

use canoa_base::Span;
use canoa_syntax::{FnDecl, NodeId, Parse, SyntaxKind as K, SyntaxRef, Tokens, View, lex, parse};

use crate::inline::Lifted;

/// One backend of `canoa.json`.
#[derive(Clone, PartialEq, Debug)]
pub struct Backend {
    pub name: String,
    /// The module of `transport`, as an import names it.
    pub transport: String,
    /// The transport module exports `local`.
    pub local: bool,
    pub options: Vec<(String, String)>,
    /// Path patterns, as workspace paths.
    pub include: Vec<String>,
}

/// The build unit that a module is read for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Unit<'a> {
    /// Every body stays and every call is direct: the editor, the formatter and the tests.
    Local,
    /// A target of `targets`: no body stays.
    Caller,
    Backend(&'a str),
}

pub struct Placement<'a> {
    pub backends: &'a [Backend],
    pub default: Option<&'a str>,
    pub unit: Unit<'a>,
}

/// What the pass must know about one module.
pub struct Module<'a> {
    /// The workspace path of the file, for `include`.
    pub path: &'a str,
    /// The module as an import names it: `shop/checkout/page`.
    pub name: &'a str,
    /// For the entry module of a backend: the import path and the function of each module that
    /// exposes server functions, in the order of the calls.
    pub exposes: Option<&'a [(String, String)]>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct PlaceError {
    pub name: &'static str,
    pub span: Span,
    pub message: String,
}

pub struct Placed {
    pub text: String,
    pub errors: Vec<PlaceError>,
    /// The function that exposes the server functions of this module, when the unit is their home.
    pub expose: Option<String>,
}

impl PlaceError {
    /// The diagnostic of the error: one code for the form of a function, one for its backend and
    /// one for the backend itself.
    pub fn diagnostic(&self) -> canoa_base::Diagnostic {
        let code = match self.name {
            "unknown-backend" | "server-function-without-backend" | "file-in-two-backends" => 5114,
            "backend-without-main" | "backend-gone" | "transport-not-found" | "transport-form" => {
                5115
            }
            _ => 5113,
        };
        canoa_base::Diagnostic::new(canoa_base::Code(code), self.span, self.message.clone())
    }
}

/// The build unit of a workspace.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Side {
    /// No unit: every body stays. The editor, the formatter and the tests.
    #[default]
    Whole,
    /// The targets of `targets`.
    Callers,
    Backend(Box<str>),
}

/// The import that leads from the file at `from` to the module at `to`, a workspace path with no
/// extension. Both are in one source folder.
fn relative_import(from: &str, to: &str) -> String {
    let from: Vec<&str> = from.split('/').collect();
    let to: Vec<&str> = to.split('/').collect();
    let folder = &from[..from.len() - 1];
    let same = folder
        .iter()
        .zip(&to[..to.len() - 1])
        .take_while(|(a, b)| a == b)
        .count();
    let mut out = if folder.len() == same {
        "./".to_string()
    } else {
        "../".repeat(folder.len() - same)
    };
    out.push_str(&to[same..].join("/"));
    out
}

fn without_extension(path: &str) -> &str {
    path.strip_suffix(".cn")
        .or_else(|| path.strip_suffix(".canoa"))
        .unwrap_or(path)
}

/// The text of each file, by workspace path.
pub(crate) type Texts = Vec<(Box<str>, std::sync::Arc<str>)>;

/// Places every source file of a project for one side. `raw` holds the texts as the files have
/// them, by workspace path. Gives the text of each file for the compiler, and the errors by path.
pub(crate) fn place_all(
    project: &crate::Project,
    side: &Side,
    raw: &std::collections::BTreeMap<Box<str>, std::sync::Arc<str>>,
) -> (Texts, Vec<(Box<str>, canoa_base::Diagnostic)>) {
    let mut texts = Vec::new();
    let mut errors = Vec::new();
    let owner = |path: &str| {
        (project.packages.iter())
            .filter(|p| crate::project::inside(path, &p.source))
            .max_by_key(|p| p.source.len())
    };
    // The module of a transport, as a workspace path with no extension.
    let transport_path = |transport: &str| -> Option<(String, &crate::Package)> {
        let (name, rest) = transport.split_once('/')?;
        let package = project.packages.iter().find(|p| &*p.name == name)?;
        Some((format!("{}/{rest}", package.source), package))
    };
    let mut backends = Vec::new();
    for config in &project.backends {
        let found = transport_path(&config.transport).and_then(|(path, _)| {
            [".cn", ".canoa"]
                .iter()
                .find_map(|ext| raw.get(format!("{path}{ext}").as_str()))
        });
        let mut local = false;
        match found {
            Some(text) => {
                local = exports(text, "local");
                for function in ["expose", "invoke"] {
                    if !exports(text, function) {
                        let message = format!(
                            "The transport module `{}` of the backend `{}` exports no function `{function}`.",
                            config.transport, config.name
                        );
                        let error = PlaceError {
                            name: "transport-form",
                            span: Span::new(0, 0),
                            message,
                        };
                        errors.push(("canoa.json".into(), error.diagnostic()));
                    }
                }
            }
            None if !raw.is_empty() => {
                let message = format!(
                    "The transport module `{}` of the backend `{}` is not found. It is `<package>/<module>`, and the package is this one or a dependency.",
                    config.transport, config.name
                );
                let error = PlaceError {
                    name: "transport-not-found",
                    span: Span::new(0, 0),
                    message,
                };
                errors.push(("canoa.json".into(), error.diagnostic()));
            }
            None => {}
        }
        backends.push(Backend {
            name: config.name.to_string(),
            transport: config.transport.to_string(),
            local,
            options: config
                .options
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            include: config.include.iter().map(|p| p.to_string()).collect(),
        });
    }
    let unit = match side {
        Side::Whole => Unit::Local,
        Side::Callers => Unit::Caller,
        Side::Backend(name) => Unit::Backend(name),
    };
    // The unit of a watch can leave `canoa.json` while the watch runs. Without this error the
    // build would write the code of a backend into the folders of the callers.
    if let Side::Backend(name) = side
        && !project.backends.iter().any(|b| &b.name == name)
    {
        let error = PlaceError {
            name: "backend-gone",
            span: Span::new(0, 0),
            message: format!(
                "This build is of the backend `{name}`, and `canoa.json` does not give it: the backend is not there, or its entry has an error."
            ),
        };
        errors.push(("canoa.json".into(), error.diagnostic()));
    }
    if let Side::Backend(name) = side
        && project
            .backends
            .iter()
            .any(|b| &b.name == name && b.main.is_none())
        && !raw.is_empty()
    {
        let message = format!(
            "The backend `{name}` has no `main` in `canoa.json`. A backend is a program: `main` names the module where it starts."
        );
        let error = PlaceError {
            name: "backend-without-main",
            span: Span::new(0, 0),
            message,
        };
        errors.push(("canoa.json".into(), error.diagnostic()));
    }
    let entry = match side {
        Side::Backend(name) => (project.backends.iter())
            .find(|b| &b.name == name)
            .and_then(|b| b.main.as_ref())
            .and_then(|(main, _)| {
                crate::project::candidates(main)
                    .into_iter()
                    .find(|p| raw.contains_key(p.as_str()))
            }),
        _ => None,
    };
    // The import of each transport differs by file: a module of the same package is a relative path.
    let place = |path: &str, text: &str, exposes: Option<&[(String, String)]>| {
        let Some(package) = owner(path) else {
            return Placed {
                text: text.into(),
                errors: Vec::new(),
                expose: None,
            };
        };
        let mut backends = backends.clone();
        for backend in &mut backends {
            if let Some((to, home)) = transport_path(&backend.transport)
                && home.name == package.name
            {
                backend.transport = relative_import(path, &to);
            }
        }
        let name = format!(
            "{}/{}",
            package.name,
            crate::workspace::module_path(path, &package.source)
        );
        let placement = Placement {
            backends: &backends,
            default: project.default_backend.as_deref(),
            unit,
        };
        rewrite(
            text,
            &placement,
            &Module {
                path,
                name: &name,
                exposes,
            },
        )
    };
    let mut exposes: Vec<(String, String)> = Vec::new();
    let mut push = |path: &str, text: &std::sync::Arc<str>, placed: Placed, texts: &mut Texts| {
        if placed.errors.is_empty() {
            let text = if placed.text == **text {
                text.clone()
            } else {
                placed.text.into()
            };
            texts.push((Box::from(path), text));
        } else {
            // The file stays as it is: the lines of the errors are the lines of the source.
            texts.push((Box::from(path), text.clone()));
            errors.extend(
                placed
                    .errors
                    .iter()
                    .map(|e| (Box::from(path), e.diagnostic())),
            );
        }
    };
    for (path, text) in raw {
        if entry.as_deref() == Some(&**path) {
            continue;
        }
        let placed = place(path, text, None);
        if let (Some(function), Some(entry), Some(package)) = (&placed.expose, &entry, owner(path))
        {
            let import = if owner(entry).is_some_and(|home| home.name == package.name) {
                relative_import(entry, without_extension(path))
            } else {
                format!(
                    "{}/{}",
                    package.name,
                    crate::workspace::module_path(path, &package.source)
                )
            };
            exposes.push((import, function.clone()));
        }
        push(path, text, placed, &mut texts);
    }
    if let Some(entry) = entry
        && let Some((path, text)) = raw.get_key_value(entry.as_str())
    {
        let placed = place(path, text, Some(&exposes));
        push(path, text, placed, &mut texts);
    }
    (texts, errors)
}

/// The name of the function that exposes the server functions of a module.
pub fn expose_name(module: &str) -> String {
    let mut name = String::from("canoaExpose");
    // Two modules never get one name: `a_b` and `a/b` differ.
    for c in module.chars() {
        match c {
            c if c.is_ascii_alphanumeric() => name.push(c),
            '_' => name.push_str("__"),
            '/' => name.push_str("_s"),
            '-' => name.push_str("_d"),
            _ => name.push_str("_x"),
        }
    }
    name
}

/// True when the text may hold something for this pass. A cheap test for the common case.
pub fn concerns(text: &str) -> bool {
    text.contains("server")
}

/// True when the module declares a function with this name.
fn exports(text: &str, name: &str) -> bool {
    let (tokens, _) = lex(text);
    let words = significant(&tokens);
    words.windows(2).any(|pair| {
        tokens.kind(pair[0]) == K::FnKw
            && tokens.kind(pair[1]) == K::Ident
            && token_text(text, &tokens, pair[1]) == name
    })
}

struct Mark {
    /// `server` or `server(name)`.
    span: Span,
    backend: Option<(String, Span)>,
    /// The offset of `fn`.
    fn_start: u32,
    /// The offset of the first word of the item: a visibility word or the mark.
    item_start: u32,
    visibility: String,
    is_async: bool,
    is_extern: bool,
}

struct ServerFn {
    mark: Mark,
    name: String,
    name_span: Span,
    /// The item, from its first word to the end of the body.
    span: Span,
    /// The text of the parameter list, with its parentheses.
    params: String,
    /// The names and types of the parameters.
    fields: Vec<(String, String)>,
    /// The text between the parameter list and the body: `: T`, or nothing.
    result: String,
    body: Span,
    home: Option<usize>,
}

pub fn rewrite(text: &str, placement: &Placement, module: &Module) -> Placed {
    let errors = Vec::new();
    if !concerns(text) && module.exposes.is_none() {
        return Placed {
            text: text.into(),
            errors,
            expose: None,
        };
    }
    // Step 1 reads the text of the source too, and it reports an inline function with an error.
    let (inline, wrong) = crate::inline::inlines(text, &parse(text));
    if !wrong.is_empty() {
        return Placed {
            text: text.into(),
            errors,
            expose: None,
        };
    }
    let lifted = crate::inline::lift(text, &inline);
    let mut placed = rewrite_lifted(text, &lifted, placement, module);
    for error in &mut placed.errors {
        error.span = lifted.source(error.span);
    }
    placed
}

fn rewrite_lifted(source: &str, lifted: &Lifted, placement: &Placement, module: &Module) -> Placed {
    let text = lifted.text.as_str();
    let mut errors = Vec::new();
    let (tokens, _) = lex(text);
    let mut out: Vec<u8> = text.as_bytes().to_vec();
    conditions(text, &tokens, placement, &mut out, &mut errors);
    let marks = marks(text, &tokens);
    for mark in &marks {
        blank(&mut out, mark.span);
    }
    let blanked = String::from_utf8(out).expect("blanking keeps the text UTF-8");
    let tree = parse(&blanked);
    if tree.has_errors() {
        // The compiler reports the syntax on the text of the source. A pass on a broken tree could
        // drop what stands after a body with no end.
        return Placed {
            text: source.into(),
            errors,
            expose: None,
        };
    }
    let mut functions = Vec::new();
    for mark in marks {
        if let Some(function) = server_fn(&blanked, &tree, mark, placement, module, &mut errors) {
            functions.push(function);
        }
    }
    if placement.unit == Unit::Local {
        // The compiler reads the word itself: every body stays and every call is direct.
        return Placed {
            text: source.into(),
            errors,
            expose: None,
        };
    }
    let mut out = blanked.clone().into_bytes();
    let mut inserts: Vec<(u32, String)> = Vec::new();
    let mut tail = String::new();
    let mut exposed = String::new();
    let mut imports: Vec<(usize, &'static str)> = Vec::new();
    let mut dropped: Vec<Span> = Vec::new();
    for function in &functions {
        let Some(home) = function.home else { continue };
        let backend = &placement.backends[home];
        let at = at_record(backend, module.name, lifted.address(&function.name));
        let record_type = record_type(&function.fields);
        let record = record_value(&function.fields);
        let call_args: Vec<String> = function
            .fields
            .iter()
            .map(|f| format!("input.{}", f.0))
            .collect();
        let is_home = match placement.unit {
            Unit::Local | Unit::Caller => false,
            Unit::Backend(name) => name == backend.name,
        };
        let head = format!(
            "{}async fn {}{}{}",
            function.mark.visibility, function.name, function.params, function.result
        );
        if is_home {
            let body_name = if backend.local {
                inserts.push((function.name_span.start, BODY_PREFIX.into()));
                format!("{BODY_PREFIX}{}", function.name)
            } else {
                function.name.clone()
            };
            let run = format!(
                "async (input: {record_type}) => await {body_name}({})",
                call_args.join(", ")
            );
            if backend.local {
                use_import(&mut imports, home, "local");
                tail.push_str(&format!(
                    "{head} {{\n  return await canoaLocal{home}({at}, {run}, {record})\n}}\n"
                ));
            }
            use_import(&mut imports, home, "expose");
            exposed.push_str(&format!("  canoaExpose{home}({at}, {run})\n"));
        } else {
            dropped.push(function.body);
            blank(&mut out, function.span);
            use_import(&mut imports, home, "invoke");
            tail.push_str(&format!(
                "{head} {{\n  return await canoaInvoke{home}({at}, {record})\n}}\n"
            ));
        }
    }
    if !dropped.is_empty() {
        let kept = String::from_utf8(out).expect("blanking keeps the text UTF-8");
        out = prune(&blanked, kept, &dropped, &tail).into_bytes();
    }
    let mut expose = None;
    if !exposed.is_empty() {
        let name = expose_name(module.name);
        tail.push_str(&format!("export fn {name}() {{\n{exposed}}}\n"));
        expose = Some(name);
    }
    if let Some(exposes) = module.exposes {
        entry(
            &blanked,
            &tree,
            exposes,
            expose.as_deref(),
            &mut inserts,
            &mut tail,
            &mut errors,
        );
    }
    for (backend, function) in imports {
        let transport = &placement.backends[backend].transport;
        let alias = format!(
            "canoa{}{}{backend}",
            function[..1].to_uppercase(),
            &function[1..]
        );
        tail.push_str(&format!(
            "import {{ {function} as {alias} }} from \"{transport}\"\n"
        ));
    }
    let mut text = String::from_utf8(out).expect("blanking keeps the text UTF-8");
    inserts.sort_by_key(|insert| std::cmp::Reverse(insert.0));
    for (at, insert) in inserts {
        text.insert_str(at as usize, &insert);
    }
    if !tail.is_empty() {
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&tail);
    }
    Placed {
        text,
        errors,
        expose,
    }
}

/// The body of a server function gets this prefix when the transport has `local`, and a function
/// with the name of the source calls `local`.
const BODY_PREFIX: &str = "canoaBody_";

fn use_import(imports: &mut Vec<(usize, &'static str)>, backend: usize, function: &'static str) {
    if !imports.contains(&(backend, function)) {
        imports.push((backend, function));
    }
}

pub(crate) fn error(
    errors: &mut Vec<PlaceError>,
    name: &'static str,
    span: Span,
    message: impl Into<String>,
) {
    errors.push(PlaceError {
        name,
        span,
        message: message.into(),
    });
}

pub(crate) fn blank(out: &mut [u8], span: Span) {
    for byte in &mut out[span.start as usize..span.end as usize] {
        if *byte != b'\n' && *byte != b'\r' {
            *byte = b' ';
        }
    }
}

pub(crate) fn is_trivia(kind: K) -> bool {
    matches!(
        kind,
        K::Whitespace | K::Newline | K::LineComment | K::BlockComment | K::DocComment
    )
}

fn significant(tokens: &Tokens) -> Vec<u32> {
    (0..tokens.len())
        .filter(|&t| !is_trivia(tokens.kind(t)))
        .collect()
}

pub(crate) fn token_text<'a>(text: &'a str, tokens: &Tokens, token: u32) -> &'a str {
    let span = tokens.span(token);
    &text[span.start as usize..span.end as usize]
}

/// The tokens of `server` or `server(name)` at `words[i]`: the name and the index after the form.
fn server_form(
    text: &str,
    tokens: &Tokens,
    words: &[u32],
    i: usize,
) -> Option<(Option<u32>, usize)> {
    let is = |at: usize, kind: K| words.get(at).is_some_and(|&t| tokens.kind(t) == kind);
    if !is(i, K::Ident) || token_text(text, tokens, words[i]) != "server" {
        return None;
    }
    if is(i + 1, K::LParen) && is(i + 2, K::Ident) && is(i + 3, K::RParen) {
        return Some((Some(words[i + 2]), i + 4));
    }
    Some((None, i + 1))
}

/// Every `server` or `server(name)` that stands before `async`, `extern` or `fn` on its line.
fn marks(text: &str, tokens: &Tokens) -> Vec<Mark> {
    let words = significant(tokens);
    let mut marks = Vec::new();
    for i in 0..words.len() {
        let Some((name, mut next)) = server_form(text, tokens, &words, i) else {
            continue;
        };
        let last = words[next - 1];
        let start = next;
        let mut is_async = false;
        let mut is_extern = false;
        while let Some(&token) = words.get(next) {
            match tokens.kind(token) {
                K::AsyncKw => is_async = true,
                K::ExternKw => is_extern = true,
                _ => break,
            }
            next += 1;
        }
        let Some(&fn_token) = words.get(next) else {
            continue;
        };
        if tokens.kind(fn_token) != K::FnKw {
            continue;
        }
        let between = tokens.span(last).end as usize..tokens.span(words[start]).start as usize;
        if text[between].contains('\n') {
            continue;
        }
        let mut first = i;
        let mut visibility = String::new();
        while first > 0 && matches!(tokens.kind(words[first - 1]), K::ExportKw | K::PublicKw) {
            first -= 1;
            visibility = format!("{} {visibility}", token_text(text, tokens, words[first]));
        }
        marks.push(Mark {
            span: Span::new(tokens.span(words[i]).start, tokens.span(last).end),
            backend: name.map(|t| (token_text(text, tokens, t).to_string(), tokens.span(t))),
            fn_start: tokens.span(fn_token).start,
            item_start: tokens.span(words[first]).start,
            visibility,
            is_async,
            is_extern,
        });
    }
    marks
}

/// `#if (server)` and `#if (server(name))`: the pass keeps the branch that holds for the unit and
/// blanks the directive around it.
fn conditions(
    text: &str,
    tokens: &Tokens,
    placement: &Placement,
    out: &mut [u8],
    errors: &mut Vec<PlaceError>,
) {
    let words = significant(tokens);
    let is = |at: usize, kind: K| words.get(at).is_some_and(|&t| tokens.kind(t) == kind);
    for i in 0..words.len() {
        if !is(i, K::HashIf) || !is(i + 1, K::LParen) {
            continue;
        }
        let alone = server_form(text, tokens, &words, i + 2)
            .filter(|&(_, next)| is(next, K::RParen) && is(next + 1, K::LBrace));
        let Some((name, next)) = alone else {
            // The word in a larger condition: the pass cannot give the checker a part of a condition.
            let mut depth = 0;
            for &word in &words[i + 1..] {
                match tokens.kind(word) {
                    K::LParen => depth += 1,
                    K::RParen => depth -= 1,
                    K::Ident if token_text(text, tokens, word) == "server" => {
                        let message = "`server` and `server(name)` stand alone in a condition: `#if (server) { }`. Put another `#if` inside or around it.";
                        error(errors, "server-condition-form", tokens.span(word), message);
                    }
                    _ => {}
                }
                if depth == 0 {
                    break;
                }
            }
            continue;
        };
        let holds = match (placement.unit, name) {
            (Unit::Local, _) => true,
            (Unit::Caller, _) => false,
            (Unit::Backend(_), None) => true,
            (Unit::Backend(unit), Some(name)) => unit == token_text(text, tokens, name),
        };
        if let Some(name) = name {
            let written = token_text(text, tokens, name);
            if !placement.backends.iter().any(|b| b.name == written) {
                let message = format!("`canoa.json` has no backend `{written}`.");
                error(errors, "unknown-backend", tokens.span(name), message);
            }
        }
        let Some(close) = closing(tokens, &words, next + 1) else {
            continue;
        };
        if (i > 0 && is(i - 1, K::HashElse))
            || (is(close + 1, K::HashElse) && is(close + 2, K::HashIf))
        {
            let message = "A condition with `server` is no part of an `#else #if` chain. Put one `#if` inside the other.";
            error(
                errors,
                "server-condition-form",
                tokens.span(words[i + 2]),
                message,
            );
            continue;
        }
        let head = Span::new(
            tokens.span(words[i]).start,
            tokens.span(words[next + 1]).end,
        );
        let body = Span::new(head.end, tokens.span(words[close]).start);
        let brace = tokens.span(words[close]);
        let other = (is(close + 1, K::HashElse) && is(close + 2, K::LBrace))
            .then(|| closing(tokens, &words, close + 2).map(|end| (close + 1, close + 2, end)))
            .flatten();
        blank(out, head);
        blank(out, brace);
        if !holds {
            blank(out, body);
        }
        if let Some((word, open, end)) = other {
            let head = Span::new(tokens.span(words[word]).start, tokens.span(words[open]).end);
            blank(out, head);
            blank(out, tokens.span(words[end]));
            if holds {
                blank(out, Span::new(head.end, tokens.span(words[end]).start));
            }
        }
    }
}

/// The index of the `}` that closes the `{` at `words[open]`.
fn closing(tokens: &Tokens, words: &[u32], open: usize) -> Option<usize> {
    let mut depth = 0;
    for (i, &token) in words.iter().enumerate().skip(open) {
        match tokens.kind(token) {
            K::LBrace => depth += 1,
            K::RBrace => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

pub(crate) fn node_span(parse: &Parse, id: NodeId) -> Span {
    let node = parse.tree.node(id);
    let end = if node.token_end < parse.tokens.len() {
        parse.tokens.starts[node.token_end as usize]
    } else {
        parse.tokens.starts.last().copied().unwrap_or(0)
    };
    Span::new(parse.tokens.starts[node.token_start as usize], end)
}

/// The node of kind `kind` that holds the token, with its parent: the smallest one.
fn node_at(parse: &Parse, kind: K, token: u32) -> Option<(NodeId, NodeId)> {
    fn walk(parse: &Parse, id: NodeId, kind: K, token: u32, found: &mut Option<(NodeId, NodeId)>) {
        for child in parse.tree.children_rev(id) {
            let node = parse.tree.node(child);
            if node.token_start <= token && token < node.token_end {
                if node.kind == kind {
                    *found = Some((child, id));
                }
                walk(parse, child, kind, token, found);
            }
        }
    }
    let mut found = None;
    walk(parse, parse.tree.root(), kind, token, &mut found);
    found
}

pub(crate) fn children(parse: &Parse, id: NodeId) -> Vec<NodeId> {
    let mut list: Vec<NodeId> = parse.tree.children_rev(id).collect();
    list.reverse();
    list
}

fn server_fn(
    text: &str,
    tree: &Parse,
    mark: Mark,
    placement: &Placement,
    module: &Module,
    errors: &mut Vec<PlaceError>,
) -> Option<ServerFn> {
    let fn_token = tree.tokens.starts.binary_search(&mark.fn_start).ok()? as u32;
    let (id, parent) = node_at(tree, K::FnDecl, fn_token)?;
    let syntax = SyntaxRef {
        text,
        parse: tree,
        id,
    };
    let decl = FnDecl::cast(syntax)?;
    let name = decl.name()?.to_string();
    let words = significant(&tree.tokens);
    let at = words.iter().position(|&t| t == fn_token)?;
    let name_span = tree.tokens.span(*words.get(at + 1)?);
    let top = tree.tree.node(parent).kind == K::Root;
    if !top {
        let message = "A `server fn` stands at the top of a module: not in a function, an `impl`, a `test` or an `#if`.";
        error(errors, "server-function-place", mark.span, message);
        return None;
    }
    if mark.is_extern {
        let message = "`server` and `extern` do not combine: an `extern fn` has no body to move.";
        error(errors, "server-extern-function", mark.span, message);
        return None;
    }
    if !mark.is_async {
        let message = "A `server fn` is `async`: a caller in another build waits for it. Write `server async fn`.";
        error(errors, "server-function-async", mark.span, message);
        return None;
    }
    let parts = children(tree, id);
    if let Some(&generic) = parts
        .iter()
        .find(|&&c| tree.tree.node(c).kind == K::TypeParamList)
    {
        let message =
            "A `server fn` is not generic: the transport gets one function with one type.";
        error(
            errors,
            "generic-server-function",
            node_span(tree, generic),
            message,
        );
        return None;
    }
    let params = decl.params()?;
    let body = decl.body()?;
    let params_span = params.syntax().span();
    let body_span = body.syntax().span();
    let mut fields = Vec::new();
    for param in children(tree, params.syntax().id) {
        if tree.tree.node(param).kind != K::Param {
            continue;
        }
        let span = node_span(tree, param);
        let node = tree.tree.node(param);
        let words: Vec<u32> = (node.token_start..node.token_end)
            .filter(|&t| !is_trivia(tree.tokens.kind(t)))
            .collect();
        let kind = |at: usize| words.get(at).map(|&t| tree.tokens.kind(t));
        // `name: Type` or `name: Type = value`.
        let mut depth = 0;
        let mut end = span.end;
        for &word in words.iter().skip(2) {
            match tree.tokens.kind(word) {
                K::LParen | K::LBrace => depth += 1,
                K::RParen | K::RBrace => depth -= 1,
                K::Eq if depth == 0 => {
                    end = tree.tokens.span(word).start;
                    break;
                }
                _ => {}
            }
        }
        let reference = text[span.start as usize..end as usize].contains('&');
        if reference || kind(0) == Some(K::SelfKw) {
            let message = "A `server fn` has no `&` parameter and no `self`: the input is a record, and a record holds values.";
            error(errors, "server-function-reference", span, message);
            return None;
        }
        let (Some(K::Ident), Some(K::Colon)) = (kind(0), kind(1)) else {
            let message = "A parameter of a `server fn` is a name with a type: `items: Item[]`. A pattern, a rest parameter and `name?` have no field in the input.";
            error(errors, "server-function-parameter", span, message);
            return None;
        };
        let ty = text[tree.tokens.span(words[1]).end as usize..end as usize].trim();
        fields.push((
            token_text(text, &tree.tokens, words[0]).to_string(),
            ty.to_string(),
        ));
    }
    let result = text[params_span.end as usize..body_span.start as usize].trim();
    if matches!(result.trim_start_matches(':').trim(), "" | "void") {
        let message = "A `server fn` returns a value: the transport sends it to the caller. Return a `bool` when there is nothing else.";
        error(errors, "server-function-result", name_span, message);
        return None;
    }
    let home = match &mark.backend {
        Some((written, span)) => {
            let found = placement.backends.iter().position(|b| &b.name == written);
            if found.is_none() {
                let message = format!("`canoa.json` has no backend `{written}`.");
                error(errors, "unknown-backend", *span, message);
            }
            found
        }
        None => {
            let matches: Vec<usize> = (0..placement.backends.len())
                .filter(|&b| {
                    placement.backends[b]
                        .include
                        .iter()
                        .any(|p| matches(p, module.path))
                })
                .collect();
            match matches.as_slice() {
                [one] => Some(*one),
                [] => {
                    let found = placement
                        .default
                        .and_then(|d| placement.backends.iter().position(|b| b.name == d));
                    if found.is_none() {
                        let message = "No backend holds this `server fn`. Write `server(name) fn`, list the folder in `include` of a backend, or set `defaultBackend` in `canoa.json`.";
                        error(
                            errors,
                            "server-function-without-backend",
                            mark.span,
                            message,
                        );
                    }
                    found
                }
                [first, second, ..] => {
                    let message = format!(
                        "The patterns of the backends `{}` and `{}` both match this file. Write `server(name) fn`.",
                        placement.backends[*first].name, placement.backends[*second].name
                    );
                    error(errors, "file-in-two-backends", mark.span, message);
                    None
                }
            }
        }
    };
    let item_start = mark.item_start;
    Some(ServerFn {
        name,
        name_span,
        span: Span::new(item_start.min(mark.span.start), body_span.end),
        params: text[params_span.start as usize..params_span.end as usize].to_string(),
        fields,
        result: text[params_span.end as usize..body_span.start as usize]
            .trim_end()
            .to_string(),
        body: body_span,
        home,
        mark,
    })
}

/// `*` matches inside one folder and `**` any number of folders.
pub fn matches(pattern: &str, path: &str) -> bool {
    fn parts(pattern: &[&str], path: &[&str]) -> bool {
        match pattern.split_first() {
            None => path.is_empty(),
            Some((&"**", rest)) => (0..=path.len()).any(|skip| parts(rest, &path[skip..])),
            Some((first, rest)) => path
                .split_first()
                .is_some_and(|(name, path)| part(first, name) && parts(rest, path)),
        }
    }
    fn part(pattern: &str, name: &str) -> bool {
        match pattern.split_once('*') {
            None => pattern == name,
            Some((before, after)) => {
                name.len() >= before.len() + after.len()
                    && name.starts_with(before)
                    && (after.is_empty()
                        || name[before.len()..].ends_with(after) && !after.contains('*'))
            }
        }
    }
    let pattern: Vec<&str> = pattern
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    let path: Vec<&str> = path
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    parts(&pattern, &path)
}

fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\n"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

fn at_record(backend: &Backend, module: &str, name: &str) -> String {
    let options: Vec<String> = backend
        .options
        .iter()
        .map(|(key, value)| format!("[{}, {}]", quoted(key), quoted(value)))
        .collect();
    let options = if options.is_empty() {
        "Map()".to_string()
    } else {
        format!("Map([{}])", options.join(", "))
    };
    format!(
        "{{ backend: {}, module: {}, name: {}, options: {options} }}",
        quoted(&backend.name),
        quoted(module),
        quoted(name)
    )
}

fn record_type(fields: &[(String, String)]) -> String {
    if fields.is_empty() {
        return "{}".into();
    }
    let fields: Vec<String> = fields
        .iter()
        .map(|(name, ty)| format!("{name}: {ty}"))
        .collect();
    format!("{{ {} }}", fields.join(", "))
}

fn record_value(fields: &[(String, String)]) -> String {
    if fields.is_empty() {
        return "{}".into();
    }
    let fields: Vec<String> = fields
        .iter()
        .map(|(name, _)| format!("{name}: {name}"))
        .collect();
    format!("{{ {} }}", fields.join(", "))
}

/// The entry module of a backend: `main` first exposes the server functions of every module.
fn entry(
    text: &str,
    tree: &Parse,
    exposes: &[(String, String)],
    own: Option<&str>,
    inserts: &mut Vec<(u32, String)>,
    tail: &mut String,
    errors: &mut Vec<PlaceError>,
) {
    if exposes.is_empty() && own.is_none() {
        return;
    }
    // `main` stands at the top of the module, or in an `#if` there: a module can hold one per target.
    let mut mains = Vec::new();
    let mut pending = vec![tree.tree.root()];
    while let Some(id) = pending.pop() {
        for child in children(tree, id) {
            match tree.tree.node(child).kind {
                K::IfDirective | K::DirectiveBody => pending.push(child),
                K::FnDecl => {
                    let decl = FnDecl::cast(SyntaxRef {
                        text,
                        parse: tree,
                        id: child,
                    });
                    let body = decl
                        .filter(|decl| decl.name() == Some("main"))
                        .and_then(|decl| decl.body());
                    mains.extend(body.map(|body| body.syntax().span().start + 1));
                }
                _ => {}
            }
        }
    }
    if mains.is_empty() {
        let message = "The entry module of a backend has `export fn main()`: the server functions are exposed before it runs.";
        error(errors, "backend-without-main", Span::new(0, 0), message);
        return;
    }
    for at in mains {
        inserts.push((at, " canoaExposeAll();".into()));
    }
    tail.push_str("fn canoaExposeAll() {\n");
    for (_, function) in exposes {
        tail.push_str(&format!("  {function}()\n"));
    }
    if let Some(own) = own {
        tail.push_str(&format!("  {own}()\n"));
    }
    tail.push_str("}\n");
    for (path, function) in exposes {
        tail.push_str(&format!("import {{ {function} }} from {}\n", quoted(path)));
    }
}

/// The names in a text that can stand for a declaration of a module.
fn names(text: &str) -> Vec<&str> {
    let (tokens, _) = lex(text);
    let words = significant(&tokens);
    (0..words.len())
        // After a `.` stands a field or a method, which is no declaration of a module.
        .filter(|&i| {
            tokens.kind(words[i]) == K::Ident && (i == 0 || tokens.kind(words[i - 1]) != K::Dot)
        })
        .map(|i| token_text(text, &tokens, words[i]))
        .collect()
}

/// Blanks the imports and the private declarations that only dropped bodies used. `source` is the
/// module before a body was dropped, `kept` the module after it, `tail` what the pass adds.
fn prune(source: &str, mut kept: String, dropped: &[Span], tail: &str) -> String {
    let mut suspects: Vec<String> = Vec::new();
    for span in dropped {
        let body = &source[span.start as usize..span.end as usize];
        suspects.extend(names(body).into_iter().map(str::to_string));
    }
    loop {
        let tree = parse(&kept);
        let used: Vec<&str> = names(&kept).into_iter().chain(names(tail)).collect();
        let count = |name: &str| used.iter().filter(|&&n| n == name).count();
        let mut cut: Option<(Span, Span)> = None;
        // The items of the module, with those in an `#if` there.
        let mut items = Vec::new();
        let mut pending = vec![tree.tree.root()];
        while let Some(id) = pending.pop() {
            for child in children(&tree, id) {
                match tree.tree.node(child).kind {
                    K::IfDirective | K::DirectiveBody => pending.push(child),
                    _ => items.push(child),
                }
            }
        }
        let words_of = |id: NodeId| -> Vec<u32> {
            let node = tree.tree.node(id);
            (node.token_start..node.token_end)
                .filter(|&t| !is_trivia(tree.tokens.kind(t)))
                .collect()
        };
        let text_at = |id: NodeId| {
            let span = node_span(&tree, id);
            &kept[span.start as usize..span.end as usize]
        };
        // The type of an `impl`, and the private types by name.
        let impl_of = |id: NodeId| -> Option<&str> {
            let words = words_of(id);
            let at = words
                .iter()
                .position(|&t| tree.tokens.kind(t) == K::ImplKw)?;
            words
                .get(at + 1)
                .map(|&t| token_text(&kept, &tree.tokens, t))
        };
        let private_type = |name: &str| {
            items.iter().copied().find(|&id| {
                let words = words_of(id);
                matches!(tree.tree.node(id).kind, K::TypeDecl | K::EnumDecl)
                    && !words
                        .iter()
                        .any(|&t| matches!(tree.tokens.kind(t), K::ExportKw | K::PublicKw))
                    && words
                        .iter()
                        .any(|&t| token_text(&kept, &tree.tokens, t) == name)
            })
        };
        'items: for &id in &items {
            let node = tree.tree.node(id);
            let span = node_span(&tree, id);
            let item = &kept[span.start as usize..span.end as usize];
            let words: Vec<u32> = (node.token_start..node.token_end)
                .filter(|&t| !is_trivia(tree.tokens.kind(t)))
                .collect();
            let text_of = |t: u32| token_text(&kept, &tree.tokens, t);
            match node.kind {
                K::FnDecl | K::ConstDecl | K::LetDecl | K::TypeDecl | K::EnumDecl => {
                    let private = !words
                        .iter()
                        .any(|&t| matches!(tree.tokens.kind(t), K::ExportKw | K::PublicKw));
                    let name = words.iter().position(|&t| {
                        matches!(
                            tree.tokens.kind(t),
                            K::FnKw | K::ConstKw | K::LetKw | K::EnumKw
                        ) || text_of(t) == "type"
                    });
                    let Some(name) = name.and_then(|at| words.get(at + 1)).map(|&t| text_of(t))
                    else {
                        continue;
                    };
                    let inside = names(item).into_iter().filter(|&n| n == name).count();
                    if private && suspects.iter().any(|s| s == name) && count(name) == inside {
                        cut = Some((span, span));
                        break 'items;
                    }
                }
                K::ImplDecl => {
                    // A private type that only dropped bodies use goes with its `impl` blocks.
                    let Some(name) = impl_of(id) else { continue };
                    let Some(decl) = private_type(name) else {
                        continue;
                    };
                    let of = |text: &str| names(text).into_iter().filter(|&n| n == name).count();
                    let own: usize = of(text_at(decl))
                        + (items.iter())
                            .filter(|&&other| {
                                tree.tree.node(other).kind == K::ImplDecl
                                    && impl_of(other) == Some(name)
                            })
                            .map(|&other| of(text_at(other)))
                            .sum::<usize>();
                    if suspects.iter().any(|s| s == name) && count(name) == own {
                        cut = Some((span, span));
                        break 'items;
                    }
                }
                K::ImportDecl => {
                    let specs: Vec<NodeId> = children(&tree, id)
                        .into_iter()
                        .filter(|&c| tree.tree.node(c).kind == K::ImportSpec)
                        .collect();
                    let local = |span: Span| -> Option<&str> {
                        names(&kept[span.start as usize..span.end as usize])
                            .last()
                            .copied()
                    };
                    let unused = |name: &str| {
                        suspects.iter().any(|s| s == name)
                            && count(name) == names(item).into_iter().filter(|&n| n == name).count()
                    };
                    if specs.is_empty() {
                        // `import * as name from "..."`
                        let star = words.iter().any(|&t| tree.tokens.kind(t) == K::Star);
                        let name = words
                            .iter()
                            .rev()
                            .find(|&&t| tree.tokens.kind(t) == K::Ident)
                            .map(|&t| text_of(t));
                        if let (true, Some(name)) = (star, name)
                            && unused(name)
                        {
                            cut = Some((span, span));
                            break 'items;
                        }
                        continue;
                    }
                    let spans: Vec<Span> = specs.iter().map(|&s| node_span(&tree, s)).collect();
                    let dead: Vec<bool> = spans
                        .iter()
                        .map(|&s| matches!(local(s), Some(name) if unused(name)))
                        .collect();
                    if dead.iter().all(|&d| d) {
                        cut = Some((span, span));
                        break 'items;
                    }
                    if let Some(at) = dead.iter().position(|&d| d) {
                        // The spec and one comma: the one after it, or the one before the last spec.
                        let spec = spans[at];
                        let rest = &kept[spec.end as usize..span.end as usize];
                        let comma = rest.find(',').filter(|&c| rest[..c].trim().is_empty());
                        let whole = match comma {
                            Some(c) => Span::new(spec.start, spec.end + c as u32 + 1),
                            None => {
                                let before = &kept[span.start as usize..spec.start as usize];
                                let c = before.rfind(',').unwrap_or(before.len());
                                Span::new(span.start + c as u32, spec.end)
                            }
                        };
                        cut = Some((whole, spec));
                        break 'items;
                    }
                }
                _ => {}
            }
        }
        let Some((span, named)) = cut else {
            return kept;
        };
        suspects.extend(
            names(&kept[named.start as usize..named.end as usize])
                .into_iter()
                .map(str::to_string),
        );
        let mut bytes = kept.into_bytes();
        blank(&mut bytes, span);
        kept = String::from_utf8(bytes).expect("blanking keeps the text UTF-8");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn backends() -> Vec<Backend> {
        vec![
            Backend {
                name: "api".into(),
                transport: "remo/rpc".into(),
                local: true,
                options: vec![("url".into(), "/".into())],
                include: vec![],
            },
            Backend {
                name: "billing".into(),
                transport: "test/bus".into(),
                local: false,
                options: vec![],
                include: vec!["src/billing/**".into()],
            },
        ]
    }

    fn placed(text: &str, unit: Unit, path: &str) -> Placed {
        let backends = backends();
        let placement = Placement {
            backends: &backends,
            default: Some("api"),
            unit,
        };
        rewrite(
            text,
            &placement,
            &Module {
                path,
                name: "shop/page",
                exposes: None,
            },
        )
    }

    const PAGE: &str = "import { orders } from \"./orders\"\nimport { ServerError, start } from \"remo/rpc\"\n\nfn secret(): string {\n  return \"s3cret\"\n}\n\nexport server async fn buy(items: Item[], note: string): Result<Receipt, ServerError> {\n  return await orders.insert(secret(), items, note)\n}\n\nserver(billing) async fn charge(order: int): Result<Receipt, ServerError> {\n  return .Ok(receipt(order))\n}\n\nexport fn page(): string {\n  start()\n  return \"page\"\n}\n";

    fn lines(text: &str) -> usize {
        text.lines().count()
    }

    #[test]
    fn a_local_unit_keeps_the_text() {
        let out = placed(PAGE, Unit::Local, "src/page.cn");
        assert!(out.errors.is_empty(), "{:?}", out.errors);
        assert_eq!(out.text, PAGE);
        assert!(!parse(&out.text).has_errors());
    }

    #[test]
    fn a_caller_gets_no_body_and_calls_invoke() {
        let out = placed(PAGE, Unit::Caller, "src/page.cn");
        assert!(out.errors.is_empty(), "{:?}", out.errors);
        assert!(!out.text.contains("s3cret"), "{}", out.text);
        assert!(
            out.text
                .contains("import { ServerError, start } from \"remo/rpc\""),
            "{}",
            out.text
        );
        assert!(
            out.text.lines().next().unwrap().trim().is_empty(),
            "{}",
            out.text
        );
        assert!(out.text.contains("export async fn buy(items: Item[], note: string): Result<Receipt, ServerError> {\n  return await canoaInvoke0({ backend: \"api\", module: \"shop/page\", name: \"buy\", options: Map([[\"url\", \"/\"]]) }, { items: items, note: note })\n}"), "{}", out.text);
        assert!(out.text.contains("canoaInvoke1({ backend: \"billing\", module: \"shop/page\", name: \"charge\", options: Map() }, { order: order })"));
        assert!(
            out.text
                .contains("import { invoke as canoaInvoke0 } from \"remo/rpc\"")
        );
        assert!(
            out.text
                .contains("import { invoke as canoaInvoke1 } from \"test/bus\"")
        );
        // No line of the source moves.
        let page = out
            .text
            .lines()
            .position(|l| l.starts_with("export fn page"))
            .unwrap();
        assert_eq!(
            page,
            PAGE.lines()
                .position(|l| l.starts_with("export fn page"))
                .unwrap()
        );
        assert!(lines(&out.text) > lines(PAGE));
        assert!(!parse(&out.text).has_errors(), "{}", out.text);
    }

    #[test]
    fn the_home_keeps_the_body_and_exposes_it() {
        let out = placed(PAGE, Unit::Backend("api"), "src/page.cn");
        assert!(out.errors.is_empty(), "{:?}", out.errors);
        assert!(out.text.contains("s3cret"));
        assert!(
            out.text
                .contains("async fn canoaBody_buy(items: Item[], note: string)")
        );
        assert!(out.text.contains("return await canoaLocal0({ backend: \"api\", module: \"shop/page\", name: \"buy\", options: Map([[\"url\", \"/\"]]) }, async (input: { items: Item[], note: string }) => await canoaBody_buy(input.items, input.note), { items: items, note: note })"), "{}", out.text);
        assert!(
            out.text
                .contains("export fn canoaExposeshop_spage() {\n  canoaExpose0(")
        );
        assert_eq!(out.expose.as_deref(), Some("canoaExposeshop_spage"));
        // `charge` lives on `billing`.
        assert!(out.text.contains("return await canoaInvoke1("));
        assert!(!out.text.contains("receipt(order)"));
        assert!(!parse(&out.text).has_errors(), "{}", out.text);
    }

    #[test]
    fn a_transport_without_local_keeps_the_direct_call() {
        let out = placed(PAGE, Unit::Backend("billing"), "src/page.cn");
        assert!(out.errors.is_empty(), "{:?}", out.errors);
        assert!(out.text.contains("async fn charge(order: int)"));
        assert!(!out.text.contains("canoaBody_"));
        assert!(out.text.contains("canoaExpose1({ backend: \"billing\", module: \"shop/page\", name: \"charge\", options: Map() }, async (input: { order: int }) => await charge(input.order))"));
    }

    #[test]
    fn a_pattern_places_a_function_without_a_name() {
        let text = "server async fn total(): Result<int, E> {\n  return .Ok(1)\n}\n";
        let out = placed(text, Unit::Backend("billing"), "src/billing/totals.cn");
        assert!(out.errors.is_empty(), "{:?}", out.errors);
        assert!(out.text.contains("canoaExpose1("), "{}", out.text);
        assert!(out.text.contains("async (input: {}) => await total()"));
    }

    #[test]
    fn conditions_keep_the_branch_of_the_unit() {
        let text = "#if (server(billing)) {\n  let gateway = 1\n} #else {\n  let gateway = 2\n}\n#if (server) {\n  let pool = 3\n}\n";
        let billing = placed(text, Unit::Backend("billing"), "src/a.cn").text;
        assert!(
            billing.contains("gateway = 1")
                && !billing.contains("gateway = 2")
                && billing.contains("pool = 3")
        );
        let api = placed(text, Unit::Backend("api"), "src/a.cn").text;
        assert!(
            !api.contains("gateway = 1") && api.contains("gateway = 2") && api.contains("pool = 3")
        );
        let caller = placed(text, Unit::Caller, "src/a.cn").text;
        assert!(caller.contains("gateway = 2") && !caller.contains("pool"));
        assert_eq!(caller.len(), text.len());
        assert!(!parse(&caller).has_errors(), "{caller}");
    }

    #[test]
    fn an_inline_function_moves_to_its_backend() {
        let text = "import { db } from \"./db\"\nexport fn form(user: string) {\n  const save = server(billing) async (title: string): Result<int, E> => {\n    return db.add(title)\n  }\n  send(() => save(user))\n}\n";
        let caller = placed(text, Unit::Caller, "src/a.cn");
        assert!(caller.errors.is_empty(), "{:?}", caller.errors);
        assert!(!caller.text.contains("db"), "{}", caller.text);
        assert!(caller.text.contains("  const save = canoaFn0 "));
        assert!(
            caller
                .text
                .contains("name: \"form.save\", options: Map() }, { title: title })")
        );
        // No line of the source moves.
        assert_eq!(
            caller.text.lines().position(|l| l.contains("send(")),
            Some(5)
        );
        assert!(!parse(&caller.text).has_errors(), "{}", caller.text);
        let home = placed(text, Unit::Backend("billing"), "src/a.cn");
        assert!(
            home.text.contains(
                "async fn canoaFn0(title: string): Result<int, E> {\n    return db.add(title)\n  }"
            ),
            "{}",
            home.text
        );
        assert!(
            home.text
                .contains("async (input: { title: string }) => await canoaFn0(input.title))")
        );
        assert!(!parse(&home.text).has_errors(), "{}", home.text);
        // The span of an error is one of the source, and the text stays.
        let text = text.replace("billing", "queue");
        let wrong = placed(&text, Unit::Caller, "src/a.cn");
        let at = wrong.errors[0].span;
        assert_eq!(&text[at.start as usize..at.end as usize], "queue");
        assert_eq!(placed(&text, Unit::Local, "src/a.cn").text, text);
    }

    #[test]
    fn wrong_forms_are_errors() {
        let name = |text: &str| -> Vec<&'static str> {
            placed(text, Unit::Caller, "src/a.cn")
                .errors
                .iter()
                .map(|e| e.name)
                .collect()
        };
        assert_eq!(
            name("server fn f(): int { return 1 }"),
            ["server-function-async"]
        );
        assert_eq!(
            name("server async fn f<T>(x: T): T { return x }"),
            ["generic-server-function"]
        );
        assert_eq!(
            name("server(queue) async fn f(): int { return 1 }"),
            ["unknown-backend"]
        );
        assert_eq!(
            name("server async fn f(&x: int): int { return 1 }"),
            ["server-function-reference"]
        );
        assert_eq!(
            name("fn g() {\n  server async fn f() {}\n}"),
            ["server-function-place"]
        );
        assert_eq!(name("#if (rust && !server) {}"), ["server-condition-form"]);
        assert_eq!(
            name("#if (server) {} #else #if (ts) {} #else {}"),
            ["server-condition-form"]
        );
        assert_eq!(
            name("server async fn f(a: int) {}"),
            ["server-function-result"]
        );
        assert_eq!(
            name("server async fn f(...a: int[]): int { return 1 }"),
            ["server-function-parameter"]
        );
        assert_eq!(
            name("server async fn f({ a }: P): int { return 1 }"),
            ["server-function-parameter"]
        );
        assert_eq!(
            name("server async fn f(a: bool = true && false, b: int=1): int { return 1 }"),
            [] as [&str; 0]
        );
        // A broken body: the file stays whole for the compiler, which reports the syntax.
        let broken = "export server async fn f(a: int): int {\n  if (a > 1) {\n  return a\n}\nexport fn after() {}\n";
        assert_eq!(placed(broken, Unit::Caller, "src/a.cn").text, broken);
        assert_eq!(name("#if (rust) {\n  const server = 1\n}"), [] as [&str; 0]);
        let backends = backends();
        let placement = Placement {
            backends: &backends,
            default: None,
            unit: Unit::Caller,
        };
        let module = Module {
            path: "src/a.cn",
            name: "shop/a",
            exposes: None,
        };
        let out = rewrite("server async fn f(): int { return 1 }", &placement, &module);
        assert_eq!(out.errors[0].name, "server-function-without-backend");
    }

    #[test]
    fn the_entry_module_exposes_every_module_first() {
        let text = "export async fn main() {\n  serve()\n}\n";
        let backends = backends();
        let placement = Placement {
            backends: &backends,
            default: Some("api"),
            unit: Unit::Backend("api"),
        };
        let exposes = vec![("./page".to_string(), "canoaExposeshop_page".to_string())];
        let module = Module {
            path: "src/api.cn",
            name: "shop/api",
            exposes: Some(&exposes),
        };
        let out = rewrite(text, &placement, &module);
        assert!(
            out.text
                .starts_with("export async fn main() { canoaExposeAll();\n  serve()\n}\n")
        );
        assert!(out.text.contains("fn canoaExposeAll() {\n  canoaExposeshop_page()\n}\nimport { canoaExposeshop_page } from \"./page\"\n"));
        assert!(!parse(&out.text).has_errors(), "{}", out.text);
    }

    #[test]
    fn a_caller_gets_nothing_that_only_bodies_use() {
        let text = "import { db, log as write } from \"./db\"\n// keys that we never export\nconst secret = \"s3cret\"\ntype Vault = { key: string }\nimpl Vault {\n  fn open(self): string {\n    return \"0pen\" + self.key\n  }\n}\n#if (rust) {\n  fn hid(): string {\n    return \"h1dden\"\n  }\n}\nfn shared(): int {\n  return 1\n}\nexport server async fn f(a: int = shared()): string {\n  const vault: Vault = { key: secret }\n  write(db)\n  return vault.open() + hid()\n}\nexport fn page(p: P): int {\n  return p.secret + shared()\n}\n";
        let out = placed(text, Unit::Caller, "src/a.cn");
        assert!(out.errors.is_empty(), "{:?}", out.errors);
        for gone in ["s3cret", "0pen", "h1dden", "Vault", "./db"] {
            assert!(!out.text.contains(gone), "{gone} in {}", out.text);
        }
        assert!(out.text.contains("fn shared(): int"));
        assert!(out.text.contains("p.secret + shared()"));
        assert!(!parse(&out.text).has_errors(), "{}", out.text);
        // The home keeps all of it.
        let home = placed(text, Unit::Backend("api"), "src/a.cn").text;
        assert!(home.contains("s3cret") && home.contains("0pen") && home.contains("h1dden"));
    }

    #[test]
    fn patterns() {
        assert!(matches("src/billing/**", "src/billing/a/b.cn"));
        assert!(matches("src/billing/**", "src/billing/b.cn"));
        assert!(!matches("src/billing/**", "src/api/b.cn"));
        assert!(matches("src/*.cn", "src/a.cn"));
        assert!(!matches("src/*.cn", "src/a/b.cn"));
        assert!(matches("src/billing/charge.cn", "src/billing/charge.cn"));
    }
}
