//! Legacy brand-name migration for persisted status banners.

use antibluff_ipc::{APP_NAME, banner_shield_active};

/// Saved banners from before the current brand still say Protect, PackAV,
/// Haltzero, or Slayzero; every old name maps onto the current [`APP_NAME`] prose.
pub(super) fn brand_status(mut banner: String) -> String {
    let replacements: [(&[&str], String); 12] = [
        (
            &[
                "Welcome to Protect",
                "Welcome to PackAV",
                "Welcome to Haltzero",
                "Welcome to Slayzero",
            ],
            format!("Welcome to {APP_NAME}"),
        ),
        (
            &[
                "Protect Antivirus Shield Active",
                "PackAV shield active",
                "Haltzero shield active",
                "Slayzero shield active",
            ],
            banner_shield_active(),
        ),
        (
            &[
                "Protect needs",
                "PackAV needs",
                "Haltzero needs",
                "Slayzero needs",
            ],
            format!("{APP_NAME} needs"),
        ),
        (
            &[
                "so Protect can",
                "so PackAV can",
                "so Haltzero can",
                "so Slayzero can",
            ],
            format!("so {APP_NAME} will"),
        ),
        (
            &[
                "Protect recorded",
                "PackAV recorded",
                "Haltzero recorded",
                "Slayzero recorded",
            ],
            format!("{APP_NAME} recorded"),
        ),
        (
            &[
                "Protect could not",
                "PackAV could not",
                "Haltzero could not",
                "Slayzero could not",
            ],
            format!("{APP_NAME} failed to"),
        ),
        (
            &[
                "Protect will keep",
                "PackAV will keep",
                "Haltzero will keep",
                "Slayzero will keep",
            ],
            format!("{APP_NAME} will keep"),
        ),
        (
            &["Haltzero scanned", "Slayzero scanned"],
            format!("{APP_NAME} scanned"),
        ),
        (
            &["Haltzero stopped", "Slayzero stopped"],
            format!("{APP_NAME} stopped"),
        ),
        (
            &[
                "Haltzero pre-install scan failed",
                "Slayzero pre-install scan failed",
            ],
            format!("{APP_NAME} pre-install scan failed"),
        ),
        (
            &[
                "Haltzero pre-install scan did not complete",
                "Slayzero pre-install scan did not complete",
            ],
            format!("{APP_NAME} pre-install scan did not complete"),
        ),
        (
            &[
                "protect_service",
                "protect_app",
                "haltzero_service",
                "haltzero_app",
            ],
            APP_NAME.to_string(),
        ),
    ];
    for (patterns, replacement) in &replacements {
        for pattern in *patterns {
            if banner.contains(pattern) {
                banner = banner.replace(pattern, replacement);
            }
        }
    }
    banner
}
