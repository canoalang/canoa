//! The syntax layer (architecture, section 6): a text becomes tokens and a lossless tree. It knows no
//! name, no type and no other file.

mod diag;
mod kind;
mod lexer;
mod parser;
mod tree;
mod view;

pub use diag::THIS_FILE;
pub use kind::{KEYWORDS, OPERATORS, SyntaxKind, WordClass};
pub use parser::is_plain_word;
pub use tree::{ChildrenRev, MAX_DEPTH, Node, NodeId, Parse, Tokens, Tree, lex, parse};
pub use view::*;
