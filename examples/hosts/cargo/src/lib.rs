// The generated tree of Canoa (TGT3). This host has no Canoa code of its own: it uses the package `shared`.
include!(concat!(env!("OUT_DIR"), "/canoa/cn_root.rs"));

use canoa::shared::todo::{Todo, open};

/// The titles of the open todos.
pub fn open_titles(todos: &[Todo]) -> Vec<String> {
    open(todos).into_iter().map(|todo| todo.title).collect()
}
