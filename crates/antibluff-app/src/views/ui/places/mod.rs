//! Install-place naming and the location-bucket engine behind the inventory's
//! location rail. Pure logic: no GPUI types.

mod buckets;
mod location;
mod naming;
mod path_rules;
#[cfg(test)]
mod tests;

pub use buckets::{LocationBucket, location_buckets};
pub use location::{install_location, location_key_label, location_parent_hint};
#[cfg(test)]
pub use naming::place_name;
pub use naming::{install_place, installs_summary};
