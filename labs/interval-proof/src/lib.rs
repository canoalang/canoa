//! L8's isolated analysis prototype. Production lowering retains its plain checks.
#![forbid(unsafe_code)]

pub mod domain;
pub mod expression;
pub mod flow;
pub mod kernels;
