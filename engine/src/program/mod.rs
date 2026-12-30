//! The parsed program. Parsing turns names into the slots of variables, but
//! reads and sets none.

mod ast;
mod parse;
mod setup;

pub use ast::*;
pub use parse::{End, Parser, Part, Whole};
pub use setup::Setup;
