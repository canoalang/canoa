//! Zip archives and class files: the names and members of the classes of the JDK and of the dependencies of Gradle.
use super::*;
use std::io::{Cursor, Read, Seek, SeekFrom};

/// The list of the class files of an archive. The bytes stay on the disk.
#[derive(Default, Debug)]
pub(super) struct Archive {
    path: PathBuf,
    /// The archive inside an `.aar`.
    inner: Option<Vec<u8>>,
    /// `java/io/File`, sorted.
    pub classes: Vec<(String, Entry)>,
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
        let letters = entries
            .iter()
            .filter_map(|(name, _)| name.split('/').next()?.chars().max());
        let last = letters.filter(|c| c.is_ascii_alphanumeric()).max();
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
        }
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
            .filter_map(|(_, entry)| Class::parse(&extract(&mut source, *entry)?))
            .collect()
    }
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
    /// The names that Kotlin declares in the class, or the classes of the parts of a file; empty for Java.
    pub declared: Vec<String>,
}

#[derive(Debug)]
pub(super) struct Member {
    pub name: String,
    pub flags: u16,
    /// `(Ljava/lang/String;)I`.
    pub descriptor: String,
}

struct Bytes<'a> {
    bytes: &'a [u8],
    at: usize,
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
    fn u4(&mut self) -> Option<usize> {
        let bytes = self.take(4)?;
        Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
    }
    /// A number of a protocol buffer.
    fn varint(&mut self) -> Option<u64> {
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
        for fields in [true, false] {
            for _ in 0..file.u2()? {
                let mut member = Member {
                    flags: file.u2()?,
                    name: pool.string(file.u2()?)?,
                    descriptor: pool.string(file.u2()?)?,
                };
                for _ in 0..file.u2()? {
                    let name = pool.text(file.u2()?);
                    let length = file.u4()?;
                    let bytes = file.take(length)?;
                    // Kotlin copies `println` and `let` into their callers, and their methods are private.
                    if name == Some(b"RuntimeInvisibleAnnotations")
                        && inline_only(&pool, bytes) == Some(true)
                    {
                        member.flags |= PUBLIC;
                    }
                }
                // Kotlin writes `-` and `$` into the names that a program cannot write.
                if member.flags & SYNTHETIC != 0 || member.name.contains(['$', '-', '<']) {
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
            if name == Some(b"RuntimeVisibleAnnotations") {
                (class.kotlin, class.declared) = metadata(&pool, bytes)
                    .map_or((None, Vec::new()), |(public, names)| (Some(public), names));
            }
        }
        Some(class)
    }
}

/// Whether the annotations of a method have `kotlin.internal.InlineOnly`.
fn inline_only(pool: &Pool, bytes: &[u8]) -> Option<bool> {
    let mut annotations = Bytes { bytes, at: 0 };
    for _ in 0..annotations.u2()? {
        if pool.text(annotations.u2()?)? == b"Lkotlin/internal/InlineOnly;" {
            return Some(true);
        }
        for _ in 0..annotations.u2()? {
            annotations.u2()?;
            value(pool, &mut annotations, &mut Vec::new(), 0)?;
        }
    }
    Some(false)
}

/// Whether the `kotlin.Metadata` of a class says that the class is public, and the names in it; `None` with no such
/// annotation.
fn metadata(pool: &Pool, bytes: &[u8]) -> Option<(bool, Vec<String>)> {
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
            let names = names
                .into_iter()
                .map(|name| String::from_utf8_lossy(name).into_owned());
            return Some((public(&data).unwrap_or(true), names.collect()));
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
            bytes.take(4)?;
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

/// The visibility in `d1` of a class: a string table with its length, then the class, whose first field is the flags.
/// The data of a file, whose first field is another one, counts as public.
fn public(data: &[&[u8]]) -> Option<bool> {
    // The bytes are the characters of the texts, after a `\0` that says so; the class file writes a character from
    // 0x80, and the zero, in two bytes.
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
    let mut data = Bytes {
        bytes: &bytes,
        at: 0,
    };
    if data.u1()? != 0 {
        return None;
    }
    let table = data.varint()?;
    data.take(usize::try_from(table).ok()?)?;
    let flags = if data.varint()? == 1 << 3 {
        data.varint()?
    } else {
        6
    };
    // Bits 1 to 3: internal, private, protected, public.
    Some(flags >> 1 & 7 == 3)
}

#[cfg(test)]
mod tests {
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
    fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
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
}
