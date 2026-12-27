//! Zip archives and class files: the names and members of the classes of the JDK and of the dependencies of Gradle.
use super::built_in::BuiltIn;
use super::metadata::{Names, Types, messages};
use super::typed::Signature;
use super::*;
use std::borrow::Cow;
use std::io::{Cursor, Read, Seek, SeekFrom};

type Aliases = Vec<(String, String)>;

/// The list of the class files of an archive. The bytes stay on the disk.
#[derive(Default, Debug)]
pub(super) struct Archive {
    pub path: PathBuf,
    /// The archive inside an `.aar`.
    inner: Option<Vec<u8>>,
    /// `java/io/File`, sorted.
    pub classes: Vec<(String, Entry)>,
    /// The `.kotlin_builtins` files.
    built_ins: Vec<Entry>,
    types: std::sync::OnceLock<Vec<BuiltIn>>,
    /// The type aliases of the folders that were asked for: the name, and the class.
    aliases: std::sync::Mutex<HashMap<String, Aliases>>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Entry {
    at: u64,
    packed: usize,
    size: usize,
    method: u16,
}

trait Source: Read + Seek {}
impl<T: Read + Seek> Source for T {}

/// The largest entry that is read.
const LARGEST: usize = 256 << 20;

impl Archive {
    /// `None` for a file that is no archive.
    pub fn open(path: &Path) -> Option<Archive> {
        let mut file = std::fs::File::open(path).ok()?;
        let entries = directory(&mut file)?;
        if path.extension().is_some_and(|kind| kind == "aar") {
            let (_, entry) = entries
                .into_iter()
                .find(|(name, _)| name == "classes.jar")?;
            let inner = extract(&mut file, entry)?;
            let entries = directory(&mut Cursor::new(&inner))?;
            return Some(Archive::of(path, Some(inner), entries));
        }
        Some(Archive::of(path, None, entries))
    }

    fn of(path: &Path, inner: Option<Vec<u8>>, entries: Vec<(String, Entry)>) -> Archive {
        // `lib/ct.sym` of the JDK holds each class for the releases whose letters name its folder; the last
        // release is the one of the JDK itself.
        let symbols = path.extension().is_some_and(|kind| kind == "sym");
        // The JDK 17 has a folder `H` with a list of modules and no class.
        let letters = entries
            .iter()
            .filter(|(name, _)| name.ends_with(".sig"))
            .filter_map(|(name, _)| name.split('/').next()?.chars().max());
        let last = letters.filter(|c| c.is_ascii_alphanumeric()).max();
        let built_ins = entries.iter();
        let built_ins = built_ins.filter(|(name, _)| name.ends_with(".kotlin_builtins"));
        let built_ins = built_ins.map(|(_, entry)| *entry).collect();
        let classes = entries.into_iter().filter_map(|(name, entry)| {
            let name = if symbols {
                let (releases, name) = name.strip_suffix(".sig")?.split_once('/')?;
                let (_, name) = name.split_once('/')?;
                last.is_some_and(|last| releases.contains(last))
                    .then_some(name)?
            } else {
                name.strip_suffix(".class")
                    .filter(|name| !name.starts_with("META-INF/"))?
            };
            (!name.ends_with("-info")).then(|| (name.to_string(), entry))
        });
        let mut classes: Vec<_> = classes.collect();
        classes.sort_by(|a, b| a.0.cmp(&b.0));
        Archive {
            path: path.into(),
            inner,
            classes,
            built_ins,
            types: Default::default(),
            aliases: Default::default(),
        }
    }

    /// The types that no class file holds.
    pub fn built_ins(&self) -> &[BuiltIn] {
        self.types.get_or_init(|| {
            if self.built_ins.is_empty() {
                return Vec::new();
            }
            let Ok(mut source) = std::fs::File::open(&self.path) else {
                return Vec::new();
            };
            let files = self.built_ins.iter();
            let types = files.filter_map(|entry| {
                super::built_in::built_ins(&self.path, &extract(&mut source, *entry)?)
            });
            // `kotlin/ranges/IntRange` has a class file too, which says more.
            let types = types.flatten().filter(|one| !self.holds(&one.name));
            types.collect()
        })
    }

    /// The classes right in a folder `java/util/`.
    pub fn folder(&self, folder: &str) -> Vec<Class> {
        let start = self.classes.partition_point(|(name, _)| **name < *folder);
        let rest = &self.classes[start..];
        let end = rest.partition_point(|(name, _)| name.starts_with(folder));
        let own = rest[..end].iter();
        let own = own.filter(|(name, _)| !name[folder.len()..].contains(['/', '$']));
        let own: Vec<_> = own.cloned().collect();
        self.read(&own)
    }

    /// The class of a type alias in a folder.
    pub fn alias(&self, folder: &str, name: &str) -> Option<String> {
        let mut known = self.aliases.lock().ok()?;
        if !known.contains_key(folder) {
            let classes = self.folder(folder).into_iter();
            let functions = classes.flat_map(|class| class.functions);
            let aliases = functions.filter(|one| one.is_alias() && one.public);
            let aliases = aliases.filter_map(|one| Some((one.name, one.receiver?)));
            known.insert(folder.into(), aliases.collect());
        }
        let found = known.get(folder)?.iter().find(|(own, _)| own == name)?;
        Some(found.1.clone())
    }

    pub fn holds(&self, class: &str) -> bool {
        let names = &self.classes;
        names
            .binary_search_by(|(other, _)| other.as_str().cmp(class))
            .is_ok()
    }

    pub fn class(&self, name: &str) -> Option<Class> {
        let at = self
            .classes
            .binary_search_by(|(other, _)| other.as_str().cmp(name))
            .ok()?;
        self.read(std::slice::from_ref(&self.classes[at])).pop()
    }

    /// The classes of these entries of `classes`.
    pub fn read(&self, entries: &[(String, Entry)]) -> Vec<Class> {
        let mut source: Box<dyn Source + '_> = match &self.inner {
            Some(bytes) => Box::new(Cursor::new(bytes)),
            None => match std::fs::File::open(&self.path) {
                Ok(file) => Box::new(file),
                Err(_) => return Vec::new(),
            },
        };
        let classes = entries.iter();
        classes
            .filter_map(|(_, entry)| {
                let mut class = Class::parse(&extract(&mut source, *entry)?)?;
                class.origin = Arc::new(NativeClass {
                    archive: self.path.clone(),
                    name: class.name.clone(),
                    file: std::mem::take(&mut class.file),
                });
                Some(class)
            })
            .collect()
    }
}

/// The source files `file` of a package in an archive: their names there and their texts. A library of many platforms can
/// have more than one.
pub(super) fn files_of(archive: &Path, package: &str, file: &str) -> Option<Vec<(String, String)>> {
    let mut source = std::fs::File::open(archive).ok()?;
    let ends = |name: &str, end: &str| {
        name.strip_suffix(end)
            .is_some_and(|before| before.is_empty() || before.ends_with('/'))
    };
    let mut entries = directory(&mut source)?;
    entries.retain(|(name, _)| ends(name, file));
    // A file of Kotlin can stand in another folder than its package says, and then its text names the package.
    let own = format!("{package}/{file}");
    entries.sort_by_key(|(name, _)| (!ends(name, &own), !name.contains("jvm"), name.len()));
    let line = format!("package {}", package.replace('/', "."));
    // No source of a person is larger, and a hover reads all of them.
    let mut left = 8 << 20;
    let found = entries.into_iter().filter_map(|(name, entry)| {
        left = usize::checked_sub(left, entry.size.max(entry.packed)).filter(|_| left > 0)?;
        let text = String::from_utf8(extract(&mut source, entry)?).ok()?;
        let mut lines = text
            .lines()
            .map(|line| line.trim().trim_end_matches(';').trim_end());
        let named = package.is_empty() || lines.any(|own| own == line);
        named.then(|| (name, text.replace("\r\n", "\n")))
    });
    Some(found.collect())
}

fn number(bytes: &[u8], at: usize, width: usize) -> Option<usize> {
    let bytes = bytes.get(at..at + width)?;
    Some(
        bytes
            .iter()
            .rev()
            .fold(0, |value, byte| value << 8 | usize::from(*byte)),
    )
}

/// The entries of the central directory of a zip archive.
fn directory(source: &mut dyn Source) -> Option<Vec<(String, Entry)>> {
    let length = source.seek(SeekFrom::End(0)).ok()?;
    // The end record and the longest comment after it.
    let tail = length.min(22 + 0xffff);
    source.seek(SeekFrom::Start(length - tail)).ok()?;
    let mut bytes = Vec::new();
    source.read_to_end(&mut bytes).ok()?;
    let end = bytes.windows(4).rposition(|four| four == b"PK\x05\x06")?;
    let (size, start) = (number(&bytes, end + 12, 4)?, number(&bytes, end + 16, 4)?);
    if size > LARGEST || start as u64 > length {
        return None;
    }
    source.seek(SeekFrom::Start(start as u64)).ok()?;
    let mut bytes = Vec::new();
    source.take(size as u64).read_to_end(&mut bytes).ok()?;
    let mut entries = Vec::new();
    let mut at = 0;
    while bytes.get(at..at + 4) == Some(b"PK\x01\x02") {
        let field = |offset, width| number(&bytes, at + offset, width);
        let name = field(28, 2)?;
        let entry = Entry {
            at: field(42, 4)? as u64,
            packed: field(20, 4)?,
            size: field(24, 4)?,
            method: field(10, 2)? as u16,
        };
        let next = at + 46 + name + field(30, 2)? + field(32, 2)?;
        let name = String::from_utf8_lossy(bytes.get(at + 46..at + 46 + name)?);
        entries.push((name.into_owned(), entry));
        at = next;
    }
    Some(entries)
}

fn extract(source: &mut dyn Source, entry: Entry) -> Option<Vec<u8>> {
    if entry.size > LARGEST || entry.packed > LARGEST {
        return None;
    }
    let mut head = [0; 30];
    source.seek(SeekFrom::Start(entry.at)).ok()?;
    source.read_exact(&mut head).ok()?;
    let skip = number(&head, 26, 2)? + number(&head, 28, 2)?;
    source.seek(SeekFrom::Current(skip as i64)).ok()?;
    let mut packed = Vec::new();
    source
        .take(entry.packed as u64)
        .read_to_end(&mut packed)
        .ok()?;
    match entry.method {
        0 => Some(packed),
        8 => miniz_oxide::inflate::decompress_to_vec_with_limit(&packed, entry.size.min(LARGEST))
            .ok(),
        _ => None,
    }
}

pub(super) const PUBLIC: u16 = 0x0001;
pub(super) const STATIC: u16 = 0x0008;
const SYNTHETIC: u16 = 0x1000;
const BRIDGE: u16 = 0x0040;

/// A class file.
#[derive(Debug, Default)]
pub(super) struct Class {
    /// `java/io/File`.
    pub name: String,
    pub flags: u16,
    /// The class and the interfaces that it extends.
    pub above: Vec<String>,
    pub fields: Vec<Member>,
    pub methods: Vec<Member>,
    /// Kotlin made the class; `false`: it is `internal` or `private` there, which the flags do not say.
    pub kotlin: Option<bool>,
    /// Whether the class holds the functions of a file of Kotlin.
    pub of_file: bool,
    /// The name of the companion object, when it is not `Companion`.
    pub companion: Option<String>,
    /// The names that Kotlin declares in the class, or the classes of the parts of a file; empty for Java.
    pub declared: Vec<String>,
    /// The functions, the properties and the type aliases that Kotlin declares in the class.
    pub functions: Vec<Declared>,
    file: String,
    pub origin: Arc<NativeClass>,
}

/// A declaration as the `kotlin.Metadata` describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Declared {
    /// The name of the method in the class file; empty for a constant, which is a field, and for a type alias.
    pub method: String,
    /// The parameters and the result in the class file.
    pub descriptor: Option<String>,
    pub name: String,
    pub getter: bool,
    pub public: bool,
    /// The number of the parameters, with the receiver of an extension.
    pub params: usize,
    pub extension: bool,
    /// The class of the receiver, `kotlin/Result`, or that of a type alias; none for a type parameter.
    pub receiver: Option<String>,
    /// The classes of the type arguments of the receiver; empty for one that is no class.
    pub arguments: Vec<String>,
    /// The declaration as Kotlin writes it.
    pub head: Option<String>,
    pub signature: Signature,
}

impl Declared {
    pub fn is_alias(&self) -> bool {
        self.method.is_empty() && !self.getter
    }
    pub fn is_constant(&self) -> bool {
        self.method.is_empty() && self.getter
    }
}

#[derive(Debug)]
pub(super) struct Member {
    pub name: String,
    pub flags: u16,
    /// `(Ljava/lang/String;)I`.
    pub descriptor: String,
}

pub(super) struct Bytes<'a> {
    pub bytes: &'a [u8],
    pub at: usize,
}

impl<'a> Bytes<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let bytes = self.bytes.get(self.at..self.at.checked_add(count)?)?;
        self.at += count;
        Some(bytes)
    }
    fn u1(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u2(&mut self) -> Option<u16> {
        self.take(2)
            .map(|bytes| u16::from_be_bytes([bytes[0], bytes[1]]))
    }
    pub fn u4(&mut self) -> Option<usize> {
        let bytes = self.take(4)?;
        Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
    }
    /// A number of a protocol buffer.
    pub fn varint(&mut self) -> Option<u64> {
        let mut value = 0;
        for shift in (0..64).step_by(7) {
            let byte = self.u1()?;
            value |= u64::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                return Some(value);
            }
        }
        None
    }
}

/// The texts and the class names of a constant pool, by index.
struct Pool<'a>(Vec<Constant<'a>>);
#[derive(Clone, Copy)]
enum Constant<'a> {
    Text(&'a [u8]),
    Class(u16),
    Other,
}

impl<'a> Pool<'a> {
    fn text(&self, index: u16) -> Option<&'a [u8]> {
        match self.0.get(usize::from(index))? {
            Constant::Text(text) => Some(text),
            _ => None,
        }
    }
    fn string(&self, index: u16) -> Option<String> {
        Some(String::from_utf8_lossy(self.text(index)?).into_owned())
    }
    fn class(&self, index: u16) -> Option<String> {
        match self.0.get(usize::from(index))? {
            Constant::Class(name) => self.string(*name),
            _ => None,
        }
    }
}

/// The names of the metadata of a class: `d2`, and the records that change them.
struct Table<'a> {
    records: Vec<&'a [u8]>,
    names: &'a [String],
}

impl Names for Table<'_> {
    fn word(&self, index: u64) -> Option<Cow<'_, str>> {
        let index = usize::try_from(index).ok()?;
        let record = self.records.get(index).copied().unwrap_or_default();
        // A name that the compiler knows, as `kotlin/Any`, is no name of a function.
        if number_of(record, 2).is_some() {
            return None;
        }
        // A name is copied for each function that has it.
        const LONGEST: usize = 300;
        let own = message(record, 6).map(String::from_utf8_lossy);
        own.or_else(|| Some(self.names.get(index)?.into()))
            .filter(|name| name.len() <= LONGEST)
    }

    fn path(&self, index: u64) -> Option<String> {
        let record = self.records.get(usize::try_from(index).ok()?).copied();
        if let Some(known) = number_of(record?, 2) {
            let names = KNOWN.split(' ').nth(usize::try_from(known).ok()?)?;
            return Some(format!("kotlin/{names}"));
        }
        let name = self.word(index)?;
        // `Ljava/io/File;`, or `java/util/Map.Entry`.
        let bare = name
            .strip_prefix('L')
            .and_then(|name| name.strip_suffix(';'));
        Some(bare.unwrap_or(&name).replace('.', "$"))
    }
}

impl Class {
    fn parse(bytes: &[u8]) -> Option<Class> {
        let mut file = Bytes { bytes, at: 0 };
        if file.u4()? != 0xCAFE_BABE {
            return None;
        }
        file.take(4)?;
        let count = usize::from(file.u2()?);
        let mut pool = Pool(vec![Constant::Other]);
        while pool.0.len() < count {
            let constant = match file.u1()? {
                1 => {
                    let length = file.u2()?;
                    Constant::Text(file.take(usize::from(length))?)
                }
                7 => Constant::Class(file.u2()?),
                tag => {
                    let width = match tag {
                        3 | 4 | 9..=12 | 17 | 18 => 4,
                        5 | 6 => 8,
                        8 | 16 | 19 | 20 => 2,
                        15 => 3,
                        _ => return None,
                    };
                    file.take(width)?;
                    // A number of eight bytes takes two places.
                    if width == 8 {
                        pool.0.push(Constant::Other);
                    }
                    Constant::Other
                }
            };
            pool.0.push(constant);
        }
        let mut class = Class {
            flags: file.u2()?,
            name: pool.class(file.u2()?)?,
            ..Class::default()
        };
        class.above.extend(pool.class(file.u2()?));
        for _ in 0..file.u2()? {
            class.above.extend(pool.class(file.u2()?));
        }
        let (mut inlined, mut refused) = (Vec::new(), Vec::new());
        let mut value_class = false;
        for fields in [true, false] {
            for _ in 0..file.u2()? {
                let mut member = Member {
                    flags: file.u2()?,
                    name: pool.string(file.u2()?)?,
                    descriptor: pool.string(file.u2()?)?,
                };
                let (mut inline, mut hidden) = (false, false);
                for _ in 0..file.u2()? {
                    let name = pool.text(file.u2()?);
                    let length = file.u4()?;
                    let bytes = file.take(length)?;
                    if name == Some(b"RuntimeInvisibleAnnotations") {
                        inline |=
                            annotated(&pool, bytes, b"Lkotlin/internal/InlineOnly;").is_some();
                    }
                    // The compiler of Kotlin refuses a name with one of these levels.
                    if name == Some(b"RuntimeVisibleAnnotations") {
                        let types: [&[u8]; 2] =
                            [b"Lkotlin/Deprecated;", b"Lkotlin/DeprecatedSinceKotlin;"];
                        let levels: [&[u8]; 4] =
                            [b"ERROR", b"HIDDEN", b"errorSince", b"hiddenSince"];
                        let texts = types.iter().flat_map(|ty| annotated(&pool, bytes, ty));
                        hidden |= texts.flatten().any(|text| levels.contains(&text));
                    }
                }
                // The annotations of the property `code` stand on `getCode$annotations`.
                if let Some(getter) = member.name.strip_suffix("$annotations").filter(|_| inline) {
                    inlined.push(getter.to_string());
                }
                if let Some(getter) = member.name.strip_suffix("$annotations").filter(|_| hidden) {
                    refused.push(getter.to_string());
                }
                // Kotlin copies `println` and `let` into their callers, and their methods are private.
                if inline {
                    member.flags |= PUBLIC;
                }
                // Kotlin writes `$` into the names that a program cannot write.
                let made = member.flags & SYNTHETIC != 0 && (fields || member.flags & BRIDGE != 0);
                value_class |= member.name == "constructor-impl";
                if made || hidden || member.name.contains(['$', '<']) {
                    continue;
                }
                if fields {
                    &mut class.fields
                } else {
                    &mut class.methods
                }
                .push(member);
            }
        }
        for _ in 0..file.u2()? {
            let name = pool.text(file.u2()?);
            let length = file.u4()?;
            let bytes = file.take(length)?;
            if name == Some(b"RuntimeVisibleAnnotations")
                && let Some(known) = metadata(&pool, bytes)
            {
                class.kotlin = Some(known.public);
                class.of_file = known.of_file;
                class.companion = known.companion;
                (class.declared, class.functions) = (known.names, known.functions);
            }
            if name == Some(b"SourceFile") {
                class.file = Bytes { bytes, at: 0 }
                    .u2()
                    .and_then(|name| pool.string(name))
                    .unwrap_or_default();
            }
        }
        // The method of a `reified` function, as `toTypedArray`, is synthetic, and the metadata names it.
        let known = class.functions.iter().map(|one| &*one.method);
        let known: std::collections::HashSet<_> = known.collect();
        class.methods.retain_mut(|method| {
            if inlined.contains(&method.name) {
                method.flags |= PUBLIC;
            }
            // `plus-WZ4Q5Ns` of a value class, as `UInt`, is a static method that takes the value first.
            let made = method.name.contains('-');
            if value_class && made && method.flags & STATIC != 0 {
                method.flags &= !STATIC;
                without_first(&mut method.descriptor);
            }
            // `equals` of a value class calls `equals-impl`, which the metadata names.
            let twice = value_class && !made && known.contains(&*format!("{}-impl", method.name));
            !twice
                && !refused.contains(&method.name)
                && (method.flags & SYNTHETIC == 0 && !made || known.contains(&*method.name))
        });
        for one in class.functions.iter_mut().filter(|one| one.is_constant()) {
            one.public &= !refused.contains(&one.name);
        }
        // The metadata writes the descriptor of that static method.
        for one in class.functions.iter_mut().filter(|_| value_class) {
            let whole = |text: &&mut String| {
                one.method.contains('-') && super::kotlin::parameters(text).len() > one.params
            };
            if let Some(descriptor) = one.descriptor.as_mut().filter(whole) {
                without_first(descriptor);
            }
        }
        Some(class)
    }
}

/// Takes the first parameter out of a descriptor.
fn without_first(descriptor: &mut String) {
    let first = super::kotlin::parameters(descriptor).first().copied();
    let first = first.map_or(0, str::len);
    descriptor.replace_range(1..1 + first, "");
}

/// The names and the texts of the annotation with this type; `None` when the annotations do not have it.
fn annotated<'a>(pool: &Pool<'a>, bytes: &[u8], wanted: &[u8]) -> Option<Vec<&'a [u8]>> {
    let mut annotations = Bytes { bytes, at: 0 };
    for _ in 0..annotations.u2()? {
        let own = pool.text(annotations.u2()?)? == wanted;
        let mut texts = Vec::new();
        for _ in 0..annotations.u2()? {
            texts.extend(pool.text(annotations.u2()?));
            value(pool, &mut annotations, &mut texts, 0)?;
        }
        if own {
            return Some(texts);
        }
    }
    None
}

/// What the `kotlin.Metadata` of a class says.
struct Known {
    public: bool,
    of_file: bool,
    companion: Option<String>,
    names: Vec<String>,
    functions: Vec<Declared>,
}

/// `None` with no annotation `kotlin.Metadata`.
fn metadata(pool: &Pool, bytes: &[u8]) -> Option<Known> {
    let mut annotations = Bytes { bytes, at: 0 };
    for _ in 0..annotations.u2()? {
        let own = pool.text(annotations.u2()?)? == b"Lkotlin/Metadata;";
        let (mut data, mut names) = (Vec::new(), Vec::new());
        for _ in 0..annotations.u2()? {
            let name = pool.text(annotations.u2()?)?;
            let mut texts = Vec::new();
            value(pool, &mut annotations, &mut texts, 0)?;
            match name {
                b"d1" => data = texts,
                b"d2" => names = texts,
                _ => {}
            }
        }
        if own {
            // The class of a file of many parts has their names in place of the data.
            let bytes = characters(&data);
            let parts = bytes.is_none() && !data.is_empty();
            let names = if bytes.is_none() { data } else { names };
            let names = names
                .into_iter()
                .map(|name| String::from_utf8_lossy(name).into_owned());
            let names: Vec<_> = names.collect();
            let data = bytes.unwrap_or_default();
            let functions = functions(&data, &names).unwrap_or_default();
            let body = halves(&data).map(|(_, body)| body);
            // The name of a class is a number, and a file has none.
            let of_file = body.is_some_and(|body| !is_class(body));
            let companion = body.filter(|body| is_class(body));
            let companion = companion.and_then(|body| number_of(body, 4));
            let companion = companion.and_then(|at| names.get(usize::try_from(at).ok()?).cloned());
            return Some(Known {
                public: public(&data).unwrap_or(true),
                of_file: parts || of_file,
                companion: companion.filter(|name| name != "Companion"),
                names,
                functions,
            });
        }
    }
    None
}

/// Reads one value of an annotation; the texts of it go to `texts`.
fn value<'a>(
    pool: &Pool<'a>,
    bytes: &mut Bytes,
    texts: &mut Vec<&'a [u8]>,
    depth: u32,
) -> Option<()> {
    const DEEPEST: u32 = 50;
    let depth = (depth < DEEPEST).then_some(depth + 1)?;
    match bytes.u1()? {
        b's' => texts.extend(pool.text(bytes.u2()?)),
        b'e' => {
            bytes.u2()?;
            texts.extend(pool.text(bytes.u2()?));
        }
        b'[' => {
            for _ in 0..bytes.u2()? {
                value(pool, bytes, texts, depth)?;
            }
        }
        b'@' => {
            bytes.u2()?;
            for _ in 0..bytes.u2()? {
                bytes.u2()?;
                value(pool, bytes, texts, depth)?;
            }
        }
        _ => {
            bytes.u2()?;
        }
    }
    Some(())
}

/// The bytes of `d1`: the characters of the texts, after a `\0` that says so. The class file writes a character from
/// 0x80, and the zero, in two bytes.
fn characters(data: &[&[u8]]) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    for text in data {
        let mut rest = text.iter();
        while let Some(&byte) = rest.next() {
            bytes.push(if byte < 0x80 {
                byte
            } else {
                byte << 6 | rest.next()? & 0x3f
            });
        }
    }
    (bytes.first() == Some(&0)).then(|| bytes.split_off(1))
}

/// A field of a protocol buffer: a number, or bytes.
pub(super) enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}

/// The fields of a message with their numbers; it ends at a damaged one.
pub(super) fn fields(bytes: &[u8]) -> impl Iterator<Item = (u64, Field<'_>)> {
    let mut rest = Bytes { bytes, at: 0 };
    std::iter::from_fn(move || {
        let key = rest.varint()?;
        let field = match key & 7 {
            0 => Field::Number(rest.varint()?),
            1 => Field::Bytes(rest.take(8)?),
            2 => {
                let length = usize::try_from(rest.varint()?).ok()?;
                Field::Bytes(rest.take(length)?)
            }
            5 => Field::Bytes(rest.take(4)?),
            _ => return None,
        };
        Some((key >> 3, field))
    })
}

pub(super) fn number_of(bytes: &[u8], wanted: u64) -> Option<u64> {
    fields(bytes).find_map(|(key, field)| match field {
        Field::Number(value) if key == wanted => Some(value),
        _ => None,
    })
}

pub(super) fn message(bytes: &[u8], wanted: u64) -> Option<&[u8]> {
    fields(bytes).find_map(|(key, field)| match field {
        Field::Bytes(value) if key == wanted => Some(value),
        _ => None,
    })
}

/// Bits 1 to 3 of the flags: internal, private, protected, public.
pub(super) fn is_public(flags: u64) -> bool {
    flags >> 1 & 7 == 3
}

/// The table of the names, and the message of the class or of the file after it.
fn halves(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut data = Bytes { bytes: data, at: 0 };
    let table = usize::try_from(data.varint()?).ok()?;
    let table = data.take(table)?;
    Some((table, &data.bytes[data.at..]))
}

/// Whether the message is a class: its third field is the number of its name, and that of a file is a function.
fn is_class(body: &[u8]) -> bool {
    let name = fields(body).find(|(key, _)| *key == 3);
    matches!(name, Some((_, Field::Number(_))))
}

/// The visibility of a class, whose first field is the flags. The data of a file, whose first field is another one,
/// counts as public.
fn public(data: &[u8]) -> Option<bool> {
    let (_, class) = halves(data)?;
    let flags = match fields(class).next() {
        Some((1, Field::Number(flags))) => flags,
        _ => 6,
    };
    Some(is_public(flags))
}

/// The classes of `kotlin` that the metadata writes as a number (`JvmNameResolverBase` of Kotlin).
const KNOWN: &str = "Any Nothing Unit Throwable Number Byte Double Float Int Long Short Boolean Char CharSequence String Comparable Enum Array ByteArray DoubleArray FloatArray IntArray LongArray ShortArray BooleanArray CharArray Cloneable Annotation collections/Iterable collections/MutableIterable collections/Collection collections/MutableCollection collections/List collections/MutableList collections/Set collections/MutableSet collections/Map collections/MutableMap collections/Map$Entry collections/MutableMap$MutableEntry collections/Iterator collections/MutableIterator collections/ListIterator collections/MutableListIterator";

/// The functions and the getters of a class or of a file (`metadata.proto` and `jvm_metadata.proto` of Kotlin).
fn functions(data: &[u8], names: &[String]) -> Option<Vec<Declared>> {
    let (table, body) = halves(data)?;
    // One record can stand for a run of names.
    let mut records = Vec::new();
    for (key, record) in fields(table) {
        if let (1, Field::Bytes(record)) = (key, record) {
            let run = number_of(record, 1).unwrap_or(1).min(names.len() as u64);
            records.extend(std::iter::repeat_n(record, run as usize));
        }
        if records.len() > names.len() {
            break;
        }
    }
    let names = Table { records, names };
    let class = is_class(body);
    let (function, property, alias) = if class { (9, 10, 11) } else { (3, 4, 5) };
    let table = message(body, 30).unwrap_or_default();
    let types = Types {
        names: &names,
        table: messages(table, 1).collect(),
        outer: Types::params(&names, if class { body } else { &[] }, 5),
    };
    let found = fields(body).filter_map(|(key, field)| {
        let Field::Bytes(one) = field else {
            return None;
        };
        let getter = key == property;
        if !getter && key != function && key != alias {
            return None;
        }
        let name = names.word(number_of(one, 2)?)?;
        if key == alias {
            return Some(Declared {
                method: String::new(),
                descriptor: None,
                name: name.to_string(),
                getter,
                public: is_public(number_of(one, 1).unwrap_or(6)),
                params: 0,
                extension: false,
                receiver: types.of(one, 6, 7).and_then(|ty| types.class(ty)),
                arguments: Vec::new(),
                head: types.alias(&name, one),
                signature: Signature::default(),
            });
        }
        let flags = number_of(one, if getter { 11 } else { 9 }).unwrap_or(6);
        let params = fields(one).filter(|(key, _)| *key == 6).count();
        let id = if getter { 10 } else { 8 };
        let extension = message(one, 5).is_some() || number_of(one, id).is_some();
        let head = types.head(&name, one, getter);
        let mut signature = message(one, 100);
        if getter {
            signature = signature.and_then(|signature| message(signature, 3));
        }
        let constant = getter && signature.is_none();
        let written = signature.and_then(|signature| names.word(number_of(signature, 2)?));
        let written = written.map(Cow::into_owned);
        let method = signature.and_then(|signature| names.word(number_of(signature, 1)?));
        Some(Declared {
            method: match constant {
                true => String::new(),
                false => method.as_ref().unwrap_or(&name).to_string(),
            },
            descriptor: written.or_else(|| types.descriptor(one, getter)),
            name: name.to_string(),
            getter,
            public: is_public(flags),
            params: usize::from(extension) + if getter { 0 } else { params },
            extension,
            receiver: head.receiver,
            arguments: head.arguments,
            head: head.text,
            signature: head.signature,
        })
    });
    Some(found.collect())
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A class file `demo/<name>` with a public method `getName`, a synthetic one, a private one,
    /// and one that Kotlin copies into its callers.
    fn class(name: &str, d1: Option<&[u8]>) -> Vec<u8> {
        let mut pool = Vec::new();
        let mut count = 1u16;
        let mut text = |bytes: &[u8]| {
            pool.push(1);
            pool.extend((bytes.len() as u16).to_be_bytes());
            pool.extend(bytes);
            count += 1;
            count - 1
        };
        let own = text(format!("demo/{name}").as_bytes());
        let above = text(b"java/lang/Object");
        let method = text(b"getName");
        let descriptor = text(b"()I");
        let annotations = text(b"RuntimeVisibleAnnotations");
        let metadata = text(b"Lkotlin/Metadata;");
        let key = text(b"d1");
        let hidden = text(b"RuntimeInvisibleAnnotations");
        let (other, inline) = (text(b"La/B;"), text(b"Lkotlin/internal/InlineOnly;"));
        let copied = text(b"println");
        let data = text(d1.unwrap_or_default());
        for name in [own, above] {
            pool.push(7);
            pool.extend(name.to_be_bytes());
        }
        // A `long` takes two places.
        pool.push(5);
        pool.extend([0; 8]);
        let own = count;
        let mut file = 0xCAFE_BABEu32.to_be_bytes().to_vec();
        let words = |file: &mut Vec<u8>, words: &[u16]| {
            for word in words {
                file.extend(word.to_be_bytes());
            }
        };
        words(&mut file, &[0, 65, count + 4]);
        file.extend(pool);
        words(&mut file, &[PUBLIC, own, own + 1, 0, 0, 4]);
        words(&mut file, &[PUBLIC, method, descriptor, 0]);
        words(&mut file, &[PUBLIC | SYNTHETIC, method, descriptor, 0]);
        words(
            &mut file,
            &[2, method, descriptor, 1, hidden, 0, 6, 1, other, 0],
        );
        words(
            &mut file,
            &[
                2, copied, descriptor, 1, hidden, 0, 10, 2, other, 0, inline, 0,
            ],
        );
        if d1.is_some() {
            words(&mut file, &[1, annotations, 0, 14, 1, metadata, 1, key]);
            file.push(b'[');
            words(&mut file, &[1]);
            file.push(b's');
            words(&mut file, &[data]);
        } else {
            words(&mut file, &[0]);
        }
        file
    }

    /// A zip archive; the second entry is packed.
    pub(in super::super) fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut file, mut directory) = (Vec::new(), Vec::new());
        for (index, (name, bytes)) in entries.iter().enumerate() {
            let packed = miniz_oxide::deflate::compress_to_vec(bytes, 6);
            let (method, body) = if index == 1 {
                (8u16, &packed[..])
            } else {
                (0, *bytes)
            };
            let mut fields = method.to_le_bytes().to_vec();
            fields.extend([0; 8]);
            fields.extend((body.len() as u32).to_le_bytes());
            fields.extend((bytes.len() as u32).to_le_bytes());
            fields.extend((name.len() as u16).to_le_bytes());
            fields.extend([0; 2]);
            directory.extend(b"PK\x01\x02\0\0\0\0\0\0");
            directory.extend(&fields);
            directory.extend([0; 10]);
            directory.extend((file.len() as u32).to_le_bytes());
            directory.extend(name.as_bytes());
            file.extend(b"PK\x03\x04\0\0\0\0");
            file.extend(&fields);
            file.extend(name.as_bytes());
            file.extend(body);
        }
        let start = file.len() as u32;
        file.extend(&directory);
        file.extend(b"PK\x05\x06\0\0\0\0\0\0\0\0");
        file.extend((directory.len() as u32).to_le_bytes());
        file.extend(start.to_le_bytes());
        file.extend([0; 2]);
        file
    }

    #[test]
    fn an_archive_gives_its_classes_and_their_members() {
        // A string table of no bytes, then the flags of an internal class, and the bytes of a public one.
        let (internal, public) = (
            [0xc0, 0x80, 0xc0, 0x80, 8, 2],
            [0xc0, 0x80, 0xc0, 0x80, 8, 6],
        );
        let jar = zip(&[
            ("demo/Java.class", &class("Java", None)),
            ("demo/Open.class", &class("Open", Some(&public))),
            ("demo/Shut.class", &class("Shut", Some(&internal))),
            ("demo/module-info.class", b""),
            ("META-INF/x.class", b""),
            ("notes.txt", b"text"),
        ]);
        let folder = std::env::temp_dir().join(format!("canoa-archive-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let check = |path: &Path| {
            let archive = Archive::open(path).unwrap();
            let names: Vec<_> = archive.classes.iter().map(|(name, _)| &**name).collect();
            assert_eq!(names, ["demo/Java", "demo/Open", "demo/Shut"]);
            let kotlin = |name| archive.class(name).unwrap().kotlin;
            assert_eq!(kotlin("demo/Java"), None);
            assert_eq!(kotlin("demo/Open"), Some(true));
            assert_eq!(kotlin("demo/Shut"), Some(false));
            let class = archive.class("demo/Open").unwrap();
            assert_eq!(class.above, ["java/lang/Object"]);
            assert_eq!(class.methods[0].descriptor, "()I");
            let public = class.methods.iter().filter(|one| one.flags & PUBLIC != 0);
            let public: Vec<_> = public.map(|method| &*method.name).collect();
            assert_eq!(
                (class.methods.len(), public),
                (3, vec!["getName", "println"])
            );
        };
        let path = folder.join("demo.jar");
        std::fs::write(&path, &jar).unwrap();
        check(&path);
        // A library of Android holds its classes in an archive inside.
        let path = folder.join("demo.aar");
        std::fs::write(&path, zip(&[("R.txt", b""), ("classes.jar", &jar)])).unwrap();
        check(&path);
        // The class list of a JDK.
        let path = folder.join("ct.sym");
        let (old, new) = (class("Old", None), class("Java", None));
        std::fs::write(
            &path,
            zip(&[
                ("89/java.base/demo/Old.sig", &old),
                ("9AB/java.base/demo/Java.sig", &new),
                // It has no class.
                ("C/system-modules", b""),
            ]),
        )
        .unwrap();
        let archive = Archive::open(&path).unwrap();
        assert_eq!(archive.classes[0].0, "demo/Java");
        assert_eq!(archive.classes.len(), 1);
        // A damaged file gives nothing, and no panic.
        for end in (0..jar.len()).step_by(7) {
            std::fs::write(&path, &jar[..end]).unwrap();
            assert!(Archive::open(&path).is_none());
        }
        // The class of a file of many parts names them.
        let bytes = class("OpenKt", Some(b"demo/OpenKt__A"));
        assert_eq!(Class::parse(&bytes).unwrap().declared, ["demo/OpenKt__A"]);
        let bytes = class("Open", Some(&public));
        for end in 0..bytes.len() {
            let _ = Class::parse(&bytes[..end]);
        }
        // A folder before the package, and arrays in arrays in an annotation.
        let path = folder.join("boot.jar");
        std::fs::write(&path, zip(&[("BOOT-INF/classes/demo/Open.class", &bytes)])).unwrap();
        let archive = Archive::open(&path).unwrap();
        assert_eq!(archive.read(&archive.classes).len(), 1);
        let classes = super::super::kotlin::Classes {
            archives: vec![Arc::new(archive)],
        };
        assert!(classes.names("BOOT-INF.classes.demo").is_empty());
        let pool = Pool(Vec::new());
        let nested = b"[\0\x01".repeat(400_000);
        let mut nested = Bytes {
            bytes: &nested,
            at: 0,
        };
        assert!(value(&pool, &mut nested, &mut Vec::new(), 0).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// A field of a protocol buffer.
    pub(in super::super) fn field(key: u8, bytes: &[u8]) -> Vec<u8> {
        [&[key << 3 | 2, bytes.len() as u8], bytes].concat()
    }

    #[test]
    fn the_metadata_of_kotlin_names_the_functions() {
        let names = ["sumOf", "sumOfInt", "hidden", "getName", "name"].map(String::from);
        // One record for the five names. A function has a name (2), flags (9) and a signature (100).
        let table = field(1, &[8, 5]);
        let mut signature = vec![100 << 3 & 0x7f | 2 | 0x80, 6, 2, 8, 1];
        let renamed = [&[16, 0, 72, 6][..], &signature].concat();
        signature.splice(2.., [4, 26, 2, 8, 3]);
        let property = [&[16, 4][..], &signature].concat();
        let body = [
            field(3, &renamed),
            // An extension of the class `name` (5) with one parameter (6).
            field(
                3,
                &[&[16, 2, 72, 0][..], &field(5, &[48, 4]), &field(6, &[])].concat(),
            ),
            field(4, &property),
            // A constant has no getter, and an alias has the class `name`.
            field(4, &[16, 2, 88, 6]),
            field(5, &[&[16, 0][..], &field(6, &[48, 4])].concat()),
        ]
        .concat();
        let data = [&[table.len() as u8][..], &table, &body].concat();
        let found = functions(&data, &names).unwrap();
        let found: Vec<_> = found
            .iter()
            .map(|one| {
                let of = one.receiver.as_deref();
                (
                    &*one.method,
                    &*one.name,
                    one.getter,
                    one.public,
                    one.params,
                    of,
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                ("sumOfInt", "sumOf", false, true, 0, None),
                ("hidden", "hidden", false, false, 2, Some("name")),
                ("getName", "name", true, true, 0, None),
                ("", "hidden", true, true, 0, None),
                ("", "sumOf", false, true, 0, Some("name")),
            ]
        );
        // Damaged data gives less, and ends.
        for end in 0..data.len() {
            functions(&data[..end], &names);
            functions(&data[..end], &[]);
        }
        let endless = [&[8][..], &field(1, &[8, 0xff, 0xff, 0xff, 0x7f]), &[]].concat();
        functions(&endless, &names);
    }
}
