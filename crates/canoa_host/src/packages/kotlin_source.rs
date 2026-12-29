//! The declarations of a source file of Kotlin that a module imports by a relative path: the packages of Kotlin have
//! class files, and such a file has none.
use super::follow::Typed;
use super::kotlin::Classes;
use super::scan::Scan;
use super::typed::{self, Signature};
use super::*;

#[derive(Debug, Default)]
pub(super) struct Source {
    pub names: Vec<NativeName>,
    types: Vec<Type>,
}

#[derive(Debug)]
struct Type {
    /// `Clock`, or `Clock.Zone` for one inside it.
    name: String,
    /// The types after its colon, or that of a `typealias`, with their packages.
    above: Vec<String>,
    /// Each member, and whether it is one of the type itself: of its companion object, a constant, or a type.
    members: Vec<(NativeName, bool)>,
}

/// The members of a type, and the types above it.
pub(super) struct Members {
    pub own: Vec<NativeName>,
    pub above: Vec<String>,
    /// The type as `NativeName::receiver` has it.
    pub path: String,
}

struct Reader<'a> {
    scan: Scan<'a>,
    source: Source,
}

impl Source {
    /// `module`: the name of the file as a module.
    pub fn parse(text: &str, path: &Path, module: &str, classes: &Classes) -> Source {
        let mut reader = Reader {
            scan: Scan::of(text, path),
            source: Source::default(),
        };
        let end = reader.scan.len();
        reader.block(0, end, None, false);
        let (imports, stars) = imports(&reader.scan);
        let mut source = reader.source;
        let known: Vec<_> = source.types.iter().map(|one| one.name.clone()).collect();
        let names = Names {
            module,
            classes,
            imports,
            stars,
            types: known,
        };
        for name in &mut source.names {
            names.complete(name, "");
        }
        for one in &mut source.types {
            for (name, _) in &mut one.members {
                names.complete(name, &one.name);
            }
            for above in &mut one.above {
                *above = names.whole(above, &one.name);
            }
        }
        source
    }

    pub fn members(&self, module: &str, name: &str, access: Access) -> Option<Members> {
        let one = self.types.iter().find(|one| one.name == name)?;
        let own = one.members.iter();
        let own = own.filter(|(_, on_type)| *on_type == (access == Access::Type));
        Some(Members {
            own: own.map(|(name, _)| name.clone()).collect(),
            above: one.above.clone(),
            path: format!("{module}/{name}"),
        })
    }
}

/// The imported names with their whole paths, and the packages of `import a.b.*`.
fn imports(scan: &Scan) -> (HashMap<String, String>, Vec<String>) {
    let (mut names, mut stars) = (HashMap::new(), Vec::new());
    for at in (0..scan.len()).filter(|at| scan.word(*at) == "import" && scan.starts_line(*at)) {
        let mut path = Vec::new();
        let mut local = None;
        let mut at = at + 1;
        while at < scan.len() && !scan.starts_line(at) && !scan.is(at, b';') {
            if scan.word(at) == "as" {
                local = Some(scan.word(at + 1));
                break;
            }
            if scan.is(at, b'*') {
                stars.push(path.join("."));
                path.clear();
            } else if !scan.word(at).is_empty() {
                path.push(scan.word(at));
            }
            at += 1;
        }
        if let Some(local) = local.or(path.last().copied()) {
            names.insert(local.to_string(), path.join("."));
        }
    }
    (names, stars)
}

/// What the names of the types of a file stand for.
struct Names<'a> {
    module: &'a str,
    classes: &'a Classes,
    imports: HashMap<String, String>,
    stars: Vec<String>,
    types: Vec<String>,
}

impl Names<'_> {
    /// The class of a name that every file has: `kotlin/collections/List`.
    fn every(&self, name: &str) -> Option<String> {
        let mut packages = EVERY_FILE.iter().chain([&"java.lang"]);
        packages.find_map(|package| self.classes.known(package, name))
    }

    /// The type with the package of each name; `outer` is the type that writes it.
    fn whole(&self, text: &str, outer: &str) -> String {
        let part = |c: char| c.is_alphanumeric() || c == '_';
        let mut out = String::new();
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            let width = match part(c) {
                true => rest.find(|c| !part(c)).unwrap_or(rest.len()),
                false => c.len_utf8(),
            };
            let (word, after) = rest.split_at(width);
            rest = after;
            if !part(c) || out.ends_with('.') {
                out.push_str(word);
                continue;
            }
            // `Zone` inside `Clock` is `Clock.Zone`.
            let mut around = Some(outer).filter(|outer| !outer.is_empty());
            let mut own = None;
            while let Some(outer) = around.filter(|_| own.is_none()) {
                own = Some(format!("{outer}.{word}")).filter(|name| self.types.contains(name));
                around = outer.rsplit_once('.').map(|(outer, _)| outer);
            }
            let own = own.or_else(|| {
                let same = self.types.iter().any(|name| name == word);
                same.then(|| word.to_string())
            });
            let star = || {
                let mut stars = self.stars.iter();
                let star = stars.find(|star| self.classes.known(star, word).is_some());
                let star = star.filter(|_| self.every(word).is_none())?;
                Some(format!("{star}.{word}"))
            };
            let found = own.map(|name| format!("{}.{name}", self.module));
            let found = found.or_else(|| self.imports.get(word).cloned());
            let found = found.or_else(star);
            let found = found.or_else(|| Some(self.every(word)?.replace('/', ".")));
            out.push_str(&found.unwrap_or_else(|| word.into()));
        }
        out
    }

    /// The class of a type with its package; none for a type parameter.
    fn class(&self, whole: &str) -> Option<String> {
        let (path, _) = typed::read(whole)?;
        match path.rsplit_once('.') {
            Some((module, _)) if files::path(module).is_some() => {
                let name = path.strip_prefix(self.module)?.strip_prefix('.')?;
                Some(format!("{}/{name}", self.module))
            }
            Some((module, name)) => {
                let known = self.classes.known(module, name);
                known.or_else(|| Some(path.replace('.', "/")))
            }
            None => self.every(path),
        }
    }

    /// The types of a declaration get their packages.
    fn complete(&self, name: &mut NativeName, outer: &str) {
        let signature = &mut name.signature;
        for text in [
            &mut signature.own,
            &mut signature.result,
            &mut signature.input,
        ] {
            *text = self.whole(text, outer);
        }
        if name.receiver.is_some() {
            let own = signature.own.clone();
            // The receiver of `fun <T> T.show()` is any value.
            let class = self.class(&own);
            name.receiver = Some(class.unwrap_or_else(|| "kotlin/Any".into()));
            let list = typed::read(&own).map_or(Vec::new(), |(_, list)| list);
            let list = list.into_iter().map(|one| {
                let null = if one.ends_with('?') { "?" } else { "" };
                let class = self.class(one);
                class.map_or(String::new(), |class| class + null)
            });
            name.arguments = list.collect();
        }
    }
}

impl Reader<'_> {
    /// The declarations of a body. `outer`: the place of the type that has it; `on_type`: it is an object.
    fn block(&mut self, from: usize, end: usize, outer: Option<usize>, on_type: bool) {
        let mut at = from;
        while at < end {
            let begins =
                at == from || self.scan.starts_line(at) || self.scan.is(at.wrapping_sub(1), b';');
            let next = begins.then(|| self.declaration(at, end, outer, on_type));
            at = match next.flatten() {
                Some(next) => next.max(at + 1),
                None => self.scan.skip(at),
            };
        }
    }

    /// The token after the brackets `<…>` at `at`.
    fn generic(&self, at: usize, end: usize) -> usize {
        let mut depth = 0;
        for one in at..end {
            depth += i32::from(self.scan.is(one, b'<'));
            depth -= i32::from(self.scan.is(one, b'>') && !self.scan.is(one - 1, b'-'));
            if depth == 0 {
                return if one == at { at } else { one + 1 };
            }
        }
        end
    }

    /// The end of the type at `from`.
    fn type_end(&self, from: usize, end: usize) -> usize {
        let scan = &self.scan;
        let mut depth = 0;
        let mut at = from;
        while at < end {
            let ends = b"{=;,)".iter().any(|mark| scan.is(at, *mark));
            let word = matches!(scan.word(at), "where" | "by" | "get" | "set");
            let line = at > from && scan.starts_line(at) && !scan.is(at, b'-');
            if depth == 0 && (ends || word || line) {
                break;
            }
            depth += i32::from(scan.is(at, b'<'));
            depth -= i32::from(scan.is(at, b'>') && !scan.is(at - 1, b'-'));
            at = scan.skip(at);
        }
        at.min(end)
    }

    /// The token after the annotation at `at`.
    fn annotation(&self, at: usize) -> usize {
        let scan = &self.scan;
        let mut at = at + 1;
        while !scan.word(at).is_empty() && (scan.is(at + 1, b'.') || scan.is(at + 1, b':')) {
            at += 2;
        }
        at = scan.skip(at);
        // `@Test (a)` has no arguments.
        if scan.is(at, b'(') && scan.gap(at).is_empty() {
            at = scan.skip(at);
        }
        at
    }

    fn add(&mut self, outer: Option<usize>, on_type: bool, name: NativeName) {
        if name.name.is_empty() {
            return;
        }
        match outer {
            Some(outer) => self.source.types[outer].members.push((name, on_type)),
            None => self.source.names.push(name),
        }
    }

    /// Reads the declaration that starts at `first`, and gives the token after it, or after its head.
    fn declaration(
        &mut self,
        first: usize,
        end: usize,
        outer: Option<usize>,
        on_type: bool,
    ) -> Option<usize> {
        let mut at = first;
        let (mut hidden, mut companion, mut is_enum) = (false, false, false);
        // The head starts at the first modifier that says something about the use.
        let mut head = None;
        while at < end {
            if self.scan.is(at, b'@') {
                at = self.annotation(at);
                continue;
            }
            match self.scan.word(at) {
                "private" | "protected" => hidden = true,
                "public" | "internal" | "open" | "override" | "final" | "expect" | "actual"
                | "external" | "tailrec" | "lateinit" => {}
                "companion" => companion = true,
                "enum" => {
                    is_enum = true;
                    head = head.or(Some(at));
                }
                "abstract" | "sealed" | "data" | "inner" | "value" | "inline" | "suspend"
                | "operator" | "infix" | "const" | "annotation" => head = head.or(Some(at)),
                "fun" if self.scan.word(at + 1) == "interface" => head = head.or(Some(at)),
                _ => break,
            }
            at += 1;
        }
        let head = head.unwrap_or(at);
        match self.scan.word(at) {
            "fun" => self.function(first, head, at, end, (outer, on_type, hidden)),
            "val" | "var" => self.property(first, head, at, end, (outer, on_type, hidden)),
            "typealias" => {
                let stop = (at..end).find(|at| self.scan.is(*at, b'='))?;
                let to = self.type_end(stop + 1, end);
                if !hidden {
                    let above = vec![self.scan.source(stop + 1, to).to_string()];
                    let name = self.type_name(first, head, at + 1, to);
                    self.source.types.push(Type {
                        name: name.name.clone(),
                        above,
                        members: Vec::new(),
                    });
                    self.add(outer, true, name);
                }
                Some(to)
            }
            "class" | "interface" | "object" => {
                let kind = (companion, is_enum, hidden);
                self.class(first, head, at, end, outer, kind)
            }
            _ => None,
        }
    }

    fn type_name(&self, first: usize, head: usize, name: usize, stop: usize) -> NativeName {
        NativeName {
            detail: Some(self.scan.head(head, stop)),
            place: self.scan.place(first, name),
            ..NativeName::new(self.scan.word(name), NativeKind::Type)
        }
    }

    /// The type that stands before the name at `name`, from `from` on.
    fn receiver(&self, from: usize, name: usize) -> Option<String> {
        let dot = name > from && self.scan.is(name - 1, b'.');
        dot.then(|| self.scan.source(from, name - 1).to_string())
    }

    fn function(
        &mut self,
        first: usize,
        head: usize,
        at: usize,
        end: usize,
        (outer, on_type, hidden): (Option<usize>, bool, bool),
    ) -> Option<usize> {
        let scan = &self.scan;
        let from = self.generic(at + 1, end);
        // `fun (() -> Unit).name()`.
        let mut open = if scan.is(from, b'(') {
            scan.skip(from)
        } else {
            from
        };
        let mut depth = 0;
        while open < end && !(depth == 0 && scan.is(open, b'(')) {
            depth += i32::from(scan.is(open, b'<'));
            depth -= i32::from(scan.is(open, b'>') && !scan.is(open - 1, b'-'));
            if scan.is(open, b'{') || scan.is(open, b'=') {
                return None;
            }
            open += 1;
        }
        if open >= end || open == from {
            return None;
        }
        let close = scan.close(open);
        let mut stop = close + 1;
        let mut result = String::new();
        if scan.is(stop, b':') {
            let ty = stop + 1;
            stop = self.type_end(ty, end);
            result = scan.source(ty, stop).to_string();
        } else if scan.is(stop, b'{') {
            result = "Unit".into();
        }
        let next = if scan.is(stop, b'{') {
            scan.skip(stop)
        } else {
            stop
        };
        if hidden {
            return Some(next);
        }
        // `(K, V)` of a last parameter `(K, V) -> R`.
        let last = typed::parts(scan.source(open + 1, close)).pop();
        let input = last.and_then(|last| {
            let (list, _) = last
                .split_once(": ")?
                .1
                .strip_prefix('(')?
                .split_once(") ->")?;
            (!list.contains('(')).then(|| list.to_string())
        });
        let receiver = self.receiver(from, open - 1);
        let name = NativeName {
            detail: Some(scan.head(head, stop)),
            place: scan.place(first, open - 1),
            signature: Signature {
                own: receiver.clone().unwrap_or_default(),
                result,
                input: input.unwrap_or_default(),
                ..Signature::default()
            },
            receiver,
            ..NativeName::new(scan.word(open - 1), NativeKind::Function)
        };
        self.add(outer, on_type, name);
        Some(next)
    }

    fn property(
        &mut self,
        first: usize,
        head: usize,
        at: usize,
        end: usize,
        (outer, on_type, hidden): (Option<usize>, bool, bool),
    ) -> Option<usize> {
        let scan = &self.scan;
        let from = self.generic(at + 1, end);
        let stops = |at: usize| {
            b":={;,)".iter().any(|mark| scan.is(at, *mark))
                || matches!(scan.word(at), "by" | "get")
                || scan.starts_line(at)
        };
        let after = (from + 1..end).find(|at| stops(*at)).unwrap_or(end);
        let mut stop = after;
        let mut result = String::new();
        if scan.is(after, b':') {
            stop = self.type_end(after + 1, end);
            result = scan.source(after + 1, stop).to_string();
        } else if scan.is(after, b'=')
            && scan.is(after + 2, b'(')
            && scan.word(after + 1).starts_with(char::is_uppercase)
        {
            // `val clock = Clock("a")`.
            result = scan.word(after + 1).to_string();
        }
        if !hidden {
            let receiver = self.receiver(from, after - 1);
            let kind = match outer.is_none() || on_type {
                true => NativeKind::Value,
                false => NativeKind::Field,
            };
            let name = NativeName {
                detail: Some(scan.head(head, stop)),
                place: scan.place(first, after - 1),
                signature: Signature {
                    own: receiver.clone().unwrap_or_default(),
                    result,
                    ..Signature::default()
                },
                receiver,
                ..NativeName::new(scan.word(after - 1), kind)
            };
            self.add(outer, on_type, name);
        }
        Some(stop)
    }

    fn class(
        &mut self,
        first: usize,
        head: usize,
        at: usize,
        end: usize,
        outer: Option<usize>,
        (companion, is_enum, hidden): (bool, bool, bool),
    ) -> Option<usize> {
        let object = self.scan.word(at) == "object";
        let named = !self.scan.word(at + 1).is_empty();
        let mut next = self.generic(at + 1 + usize::from(named), end);
        // `class Clock @Inject internal constructor(`.
        loop {
            if self.scan.is(next, b'@') {
                next = self.annotation(next);
            } else if matches!(
                self.scan.word(next),
                "public" | "private" | "internal" | "protected" | "constructor"
            ) {
                next += 1;
            } else {
                break;
            }
        }
        let list = self.scan.is(next, b'(').then_some(next);
        if list.is_some() {
            next = self.scan.skip(next);
        }
        let mut above = Vec::new();
        if self.scan.is(next, b':') {
            loop {
                let from = next + 1;
                let mut stop = from;
                while stop < end
                    && !b"({,;".iter().any(|mark| self.scan.is(stop, *mark))
                    && self.scan.word(stop) != "by"
                    && (stop == from || !self.scan.starts_line(stop))
                {
                    stop = match self.scan.is(stop, b'<') {
                        true => self.generic(stop, end),
                        false => stop + 1,
                    };
                }
                above.push(self.scan.source(from, stop).to_string());
                next = if self.scan.is(stop, b'(') {
                    self.scan.skip(stop)
                } else {
                    stop
                };
                if self.scan.word(next) == "by" {
                    while next < end
                        && !self.scan.is(next, b',')
                        && !self.scan.is(next, b'{')
                        && !self.scan.starts_line(next)
                    {
                        next = self.scan.skip(next);
                    }
                }
                if !self.scan.is(next, b',') {
                    break;
                }
            }
        }
        // `where T : Any`.
        if self.scan.word(next) == "where" {
            while next < end && !self.scan.is(next, b'{') {
                next = self.scan.skip(next);
            }
        }
        let body = self.scan.is(next, b'{').then_some(next);
        let after = body.map_or(next, |open| self.scan.skip(open));
        if hidden {
            return Some(after);
        }
        if companion {
            if let (Some(open), Some(_)) = (body, outer) {
                self.block(open + 1, self.scan.close(open), outer, true);
            }
            return Some(after);
        }
        if !named {
            return None;
        }
        let name = self.type_name(first, head, at + 1, next);
        let whole = match outer {
            Some(outer) => format!("{}.{}", self.source.types[outer].name, name.name),
            None => name.name.clone(),
        };
        self.add(outer, true, name);
        if is_enum {
            above.push(format!("Enum<{whole}>"));
        }
        let own = self.source.types.len();
        self.source.types.push(Type {
            name: whole.clone(),
            above,
            members: Vec::new(),
        });
        if let Some(open) = list {
            let close = self.scan.close(open);
            for at in open + 1..close {
                if !matches!(self.scan.word(at), "val" | "var") {
                    continue;
                }
                let before = [at - 1, at.saturating_sub(2).max(open)];
                let hidden = before
                    .iter()
                    .any(|at| matches!(self.scan.word(*at), "private" | "protected"));
                self.property(at, at, at, close, (Some(own), false, hidden));
            }
        }
        if let Some(open) = body {
            let close = self.scan.close(open);
            let mut from = open + 1;
            if is_enum {
                from = self.constants(from, close, own);
                for (name, detail, result) in [
                    (
                        "entries",
                        format!("val entries: EnumEntries<{whole}>"),
                        "List",
                    ),
                    ("values", format!("fun values(): Array<{whole}>"), "Array"),
                    (
                        "valueOf",
                        format!("fun valueOf(value: String): {whole}"),
                        "",
                    ),
                ] {
                    let kind = match detail.starts_with("val") {
                        true => NativeKind::Value,
                        false => NativeKind::Function,
                    };
                    let result = match result {
                        "" => whole.clone(),
                        list => format!("{list}<{whole}>"),
                    };
                    let name = NativeName {
                        detail: Some(detail),
                        signature: Signature {
                            result,
                            ..Signature::default()
                        },
                        ..NativeName::new(name, kind)
                    };
                    self.add(Some(own), true, name);
                }
            }
            self.block(from, close, Some(own), object);
        }
        Some(after)
    }

    /// The constants of an enum, and the token after them.
    fn constants(&mut self, mut at: usize, end: usize, own: usize) -> usize {
        while at < end {
            let first = at;
            while self.scan.is(at, b'@') {
                at = self.annotation(at);
            }
            if self.scan.word(at).is_empty() {
                break;
            }
            let name = NativeName {
                detail: Some(self.scan.word(at).into()),
                place: self.scan.place(first, at),
                ..NativeName::new(self.scan.word(at), NativeKind::Variant)
            };
            self.add(Some(own), true, name);
            at += 1;
            while at < end && !self.scan.is(at, b',') && !self.scan.is(at, b';') {
                at = self.scan.skip(at);
            }
            if !self.scan.is(at, b',') {
                break;
            }
            at += 1;
        }
        at
    }
}

impl Packages {
    /// The declarations of the file that a module names; none for a package.
    pub(super) fn kotlin_source(&mut self, root: &Path, module: &str) -> Option<Arc<Source>> {
        let (path, after) = files::path(module)?;
        let own = &module[..module.len() - after.len()];
        let classes = Classes::new(root, &mut self.archives, &mut self.jars);
        let parse = |path: &Path| Some(Source::parse(&read(path)?, path, own, &classes));
        self.kotlin.get(&root.join(path), parse)
    }

    /// The members of a type that such a file declares, with those of the types above it.
    pub(super) fn kotlin_source_members(
        &mut self,
        root: &Path,
        module: &str,
        written: Written,
        access: Access,
        extensions: &[NativeName],
    ) -> Vec<NativeName> {
        // A type can name itself above it.
        const DEEPEST: usize = 100;
        let mut found = Vec::new();
        let mut work = vec![(module.to_string(), written.name.to_string())];
        let mut at = 0;
        while let Some((module, name)) = work.get(at).cloned().filter(|_| at < DEEPEST) {
            at += 1;
            let Some(source) = self.kotlin_source(root, &module) else {
                let classes = Classes::new(root, &mut self.archives, &mut self.jars);
                found.extend(classes.members(&module, &name, access, &[], extensions));
                continue;
            };
            // `cn_native_x.Clock` has the type `Zone` inside `Clock`.
            let (own, outer) = module.split_once('.').unwrap_or((&module, ""));
            let name = match outer {
                "" => name,
                outer => format!("{outer}.{name}"),
            };
            let Some(members) = source.members(own, &name, access) else {
                continue;
            };
            found.extend(members.own);
            let of_type = extensions.iter();
            let of_type = of_type.filter(|one| one.receiver.as_ref() == Some(&members.path));
            found.extend(of_type.filter(|_| access == Access::Value).cloned());
            // The type itself has the members of an alias, and not those of a class above it.
            let alias = source.is_alias(&name);
            if access == Access::Type && !alias {
                continue;
            }
            let any = (!alias).then(|| "kotlin.Any".to_string());
            for ty in members.above.into_iter().chain(any) {
                let Some(ty) = Typed::read(Target::Kotlin, &ty, &[]) else {
                    continue;
                };
                let classes = Classes::new(root, &mut self.archives, &mut self.jars);
                let known = |module: &&String| {
                    files::path(module).is_some() || classes.known(module, &ty.name).is_some()
                };
                if let Some(module) = ty.modules.iter().find(known) {
                    let next = (module.clone(), ty.name.clone());
                    if !work.contains(&next) {
                        work.push(next);
                    }
                }
            }
        }
        found
    }
}

impl Source {
    fn is_alias(&self, name: &str) -> bool {
        let mut names = self.names.iter();
        names.any(|one| {
            let head = one.detail.as_deref().unwrap_or_default();
            one.name == name && head.starts_with("typealias ")
        })
    }
}
