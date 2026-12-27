//! The packages of `canoa install` (TOOL14): versions and ranges, `.npmrc`, the documents of a registry, the tree of
//! `node_modules`, the lockfiles of npm, bun and pnpm, and the files of an archive. Pure: `canoa_host` has the network
//! and the disk.

mod archive;
mod bun;
mod json;
mod lock;
mod npm;
mod package;
mod pnpm;
mod rc;
mod semver;
mod tree;
mod workspace;
mod yaml;

pub use archive::{ArchiveFile, archive_files};
pub use lock::{Format, Lock};
pub use package::{Installed, Manifest, Metadata, Package, Platform};
pub use rc::{Rc, encode};
pub use tree::{Registry, Request, Tree, folder_name, parent_folder};
pub use workspace::covers;

/// Whether a name can be a folder of `node_modules`. A name comes from the network and from files of others, and it
/// becomes a path.
pub fn is_package_name(name: &str) -> bool {
    let part = |part: &str| {
        !part.is_empty()
            && !part.starts_with('.')
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte))
    };
    let whole = match name.strip_prefix('@') {
        Some(scoped) => scoped
            .split_once('/')
            .is_some_and(|(scope, name)| part(scope) && part(name)),
        None => part(name),
    };
    whole && name.len() <= 214 && name != "node_modules"
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_package_name_is_one_folder_or_a_scope_and_a_folder() {
        for good in [
            "a",
            "is-odd",
            "@types/node",
            "JSONStream",
            "lodash.merge",
            "_x",
        ] {
            assert!(super::is_package_name(good), "{good}");
        }
        for bad in [
            "",
            ".",
            "..",
            ".bin",
            "a/b",
            "../a",
            "@a",
            "@a/",
            "@/a",
            "@a/..",
            "@../a",
            "a\\b",
            "C:a",
            "node_modules",
            "@a/b/c",
            "a b",
            "a\0",
        ] {
            assert!(!super::is_package_name(bad), "{bad:?}");
        }
    }
}
