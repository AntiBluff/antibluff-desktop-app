//! The Settings page's Model settings section: Stage-4 auditor configuration.
//!
//! "Jev judges the code; the generative LLM audits what Jev cannot decide" — both are
//! configured here, from the app's own config, and both are probed through the same code
//! path scans use. What they spend is drawn by [`super::usage`].
//!
//! Each auditor is one group: a band with its name, role, state and switch,
//! then its fields — one bare label each, no hint lines under them. The
//! API-key fields stay masked until their eye toggle reveals
//! them (the saved value is unaffected). The Model fields carry a dropdown
//! that lists what the provider itself returns from its models route —
//! fetched on a background thread once a key is present
//! (a localhost endpoint needs none), so a model is picked, not typed. The
//! listing routes are derived from the configured base, whatever the
//! provider: chat endpoints list at their own base (`GET {base}/models`),
//! and a SystemOne base ending in `/systemone` tries the provider's route
//! beside it first (TypeSafe `GET /v1/models`, Sarvam `GET /v2/models`),
//! then the base itself.

mod actions;
mod catalog;
mod form;
mod local_discovery;
mod menu;
mod probe;
mod section;
#[cfg(test)]
mod tests;
mod trigger;
