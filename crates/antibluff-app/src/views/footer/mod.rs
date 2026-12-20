//! The sidebar activity card: a presence state machine (open / hold / dismiss),
//! a content snapshot derived from live state, and its spring-animated render.

mod parts;
mod presence;
mod render;
mod snapshot;

pub(crate) use presence::FooterPresence;
