//! Open the installed file that a finding points at, on the line that blocked it.

mod editor;
mod excerpt;
mod resolve;
#[cfg(test)]
mod tests;

pub use editor::open_finding;
pub use excerpt::{CodeLine, excerpt_from_source, finding_locus, read_code_excerpt};
#[cfg(test)]
pub use resolve::resolve_finding_file;
