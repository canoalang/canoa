//! Write plans and the manifest of an output folder (architecture, section 12.7; PRJ6).

use canoa_ir::OutputFile;

use crate::internal::VERSION;

/// `.canoa-manifest.json` of an output folder (PRJ6).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Manifest {
    pub owner: Box<str>,
    pub version: Box<str>,
    pub files: Vec<(Box<str>, u64)>,
}

/// What the host does with an output folder. The host writes a file only when its bytes differ,
/// and removes a file only when it also starts with the header line of PRJ6.
pub struct WritePlan<'a> {
    pub write: Vec<&'a OutputFile>,
    pub remove: Vec<Box<str>>,
    pub fresh: Vec<Box<str>>,
    pub tool_folder: bool,
    pub manifest: Manifest,
}

/// The plan of PRJ6 for one output folder. `owner` is the path of the root `canoa.json` relative to
/// the folder of the manifest, with `/`. Pure: the same outputs and manifest give the same plan.
pub fn plan_writes<'a>(
    outputs: &'a [OutputFile],
    before: &Manifest,
    owner: &str,
    tool_folder: bool,
) -> Result<WritePlan<'a>, Box<str>> {
    if !before.owner.is_empty() && *before.owner != *owner {
        return Err(before.owner.clone());
    }
    let mut write: Vec<&OutputFile> = outputs.iter().collect();
    write.sort_by(|a, b| a.path.cmp(&b.path));
    let files = write
        .iter()
        .map(|file| (file.path.clone(), fnv1a64(file.text.as_bytes())))
        .collect();
    let remove = before
        .files
        .iter()
        .filter(|(path, _)| write.binary_search_by(|file| file.path.cmp(path)).is_err())
        .map(|(path, _)| path.clone())
        .collect();
    let fresh = write
        .iter()
        .filter(|file| !before.files.iter().any(|(path, _)| path == &file.path))
        .map(|file| file.path.clone())
        .collect();
    Ok(WritePlan {
        write,
        fresh,
        tool_folder,
        remove,
        manifest: Manifest {
            owner: owner.into(),
            version: VERSION.into(),
            files,
        },
    })
}

/// FNV-1a, 64 bits: the hash of a file in the manifest.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use canoa_ir::{SpanMap, header_line};
    use expect_test::expect;

    use super::*;

    fn output(path: &str, text: &str) -> OutputFile {
        OutputFile {
            path: path.into(),
            text: format!("{}\n{text}", header_line("src/main.cn")),
            map: SpanMap::default(),
            type_text: Vec::new(),
        }
    }

    fn manifest(owner: &str, files: &[&str]) -> Manifest {
        Manifest {
            owner: owner.into(),
            version: "0.0.1".into(),
            files: files.iter().map(|path| (Box::from(*path), 1)).collect(),
        }
    }

    #[test]
    fn fnv1a64_gives_the_published_values() {
        assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn a_plan_writes_every_output_and_removes_what_is_gone() {
        let outputs = [output("main.cn.ts", "b"), output("api/user.cn.ts", "a")];
        let before = manifest(
            "../canoa.json",
            &["api/old.cn.ts", "main.cn.ts", "zz.cn.ts"],
        );
        let plan = plan_writes(&outputs, &before, "../canoa.json", false).unwrap();
        let written: Vec<&str> = plan.write.iter().map(|file| &*file.path).collect();
        assert_eq!(written, ["api/user.cn.ts", "main.cn.ts"]);
        assert_eq!(
            plan.remove,
            [Box::from("api/old.cn.ts"), Box::from("zz.cn.ts")]
        );
        expect![[r#"
            {
              "owner": "../canoa.json",
              "version": "0.1.0",
              "files": [
                { "path": "api/user.cn.ts", "hash": "3065dc43a73e3a7b" },
                { "path": "main.cn.ts", "hash": "3065dd43a73e3c2e" }
              ]
            }
        "#]]
        .assert_eq(&plan.manifest.to_json().replace(VERSION, "0.1.0"));
        // The same inputs give the same plan.
        assert_eq!(
            plan_writes(&outputs, &before, "../canoa.json", false)
                .unwrap()
                .manifest,
            plan.manifest
        );
    }

    #[test]
    fn a_plan_removes_nothing_of_another_project() {
        let outputs = [output("main.cn.ts", "b")];
        let other = manifest("../../other/canoa.json", &["old.cn.ts"]);
        assert_eq!(
            plan_writes(&outputs, &other, "../canoa.json", false).err(),
            Some(other.owner.clone())
        );
        let unowned = manifest("", &["old.cn.ts"]);
        assert_eq!(
            plan_writes(&outputs, &unowned, "../canoa.json", false)
                .unwrap()
                .remove,
            [Box::from("old.cn.ts")]
        );
        assert!(
            plan_writes(&outputs, &Manifest::default(), "../canoa.json", false)
                .unwrap()
                .remove
                .is_empty()
        );
    }
}
