//! Grouping install locations into sorted, disambiguated rail buckets.

use std::collections::HashMap;

use super::location::InstallLocation;
use super::path_rules::split_path;

/// Folders grouped for the inventory location rail, busiest first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocationBucket {
    pub key: String,
    pub label: String,
    pub path: String,
    pub count: usize,
}

/// Count each place once per occurrence. Callers dedupe a package's copies first.
/// Equal names from different directories pick up a parent segment so they stay distinct.
pub fn location_buckets<I>(places: I) -> Vec<LocationBucket>
where
    I: IntoIterator<Item = InstallLocation>,
{
    let mut by_key: HashMap<String, LocationBucket> = HashMap::new();
    for place in places {
        by_key
            .entry(place.key.clone())
            .and_modify(|bucket| bucket.count += 1)
            .or_insert(LocationBucket {
                key: place.key,
                label: place.label,
                path: place.path,
                count: 1,
            });
    }
    let mut buckets: Vec<_> = by_key.into_values().collect();
    disambiguate_labels(&mut buckets);
    buckets.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| {
                a.label
                    .to_ascii_lowercase()
                    .cmp(&b.label.to_ascii_lowercase())
            })
            .then_with(|| a.key.cmp(&b.key))
    });
    buckets
}

/// Widen labels that collide within a bucket list, pulling parent segments
/// from each path, until every label is unique or eight rounds pass.
fn disambiguate_labels(buckets: &mut [LocationBucket]) {
    for _ in 0..8 {
        let mut counts: HashMap<String, usize> = HashMap::new();
        for bucket in buckets.iter() {
            *counts.entry(bucket.label.clone()).or_default() += 1;
        }
        let mut changed = false;
        for bucket in buckets.iter_mut() {
            if counts.get(&bucket.label).copied().unwrap_or(0) <= 1 || bucket.path.is_empty() {
                continue;
            }
            let next = widen_label(&bucket.path, &bucket.label);
            if next != bucket.label {
                bucket.label = next;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

/// One segment longer than `label`: `…/` plus that many tail segments of the
/// path, or the whole path when it has no more.
fn widen_label(path: &str, label: &str) -> String {
    let parts = split_path(path);
    let label_parts = split_path(label);
    let n = label_parts.len() + 1;
    if parts.len() <= n {
        return path.to_string();
    }
    format!("…/{}", parts[parts.len() - n..].join("/"))
}
