//! Bundled template files for the "Create example" skill action.

/// The example skill "Create example" writes, under the app's skills folder.
/// Its rule ids carry the `SKILL-` prefix the loader enforces, so it doubles
/// as a copy-paste template for every payload.
pub(super) const EXAMPLE_SKILL_ID: &str = "example-typosquat-beacons";

/// The example `SKILL.md`.
pub(super) const EXAMPLE_SKILL_MD: &str = r#"---
name: Typosquat beacon lookalikes
description: Use when a package pings a webhook or chat-bot domain one edit away from its own name, or from a famous package's name; covers npm and pypi exfil-beacon shapes.
ecosystems: npm, pypi
---
Treat a webhook or chat-bot destination whose name is within one edit
(Damerau-Levenshtein = 1) of the package's own name — or of a famous package's
name — as a strong signal: the classic exfiltrate-into-a-lookalike-domain shape.

Before convicting, gather the evidence: `search_files` for the domain, then
`read_file` around the hits and check that the same code also reads
credentials, tokens, or the environment. A lookalike domain that only receives
analytics pings the package itself documents is not exfiltration — call it
benign and say why.
"#;

/// The example `rules/webhook-lookalike.yar`, in the engine's YARA subset with
/// the loader-enforced id prefix.
pub(super) const EXAMPLE_SKILL_YAR: &str = r#"rule Lookalike_Webhook_Beacon {
    meta:
        id = "SKILL-EXAMPLE-TYPOSQUAT-BEACONS-001"
        title = "Beacon to a chat-bot webhook one edit from the package's own name"
        description = "Detects Discord/Telegram/Slack webhook endpoints in a package that also reads credential stores"
        severity = "HIGH"
        confidence = "MEDIUM"
        category = "credential_exfiltration"
        cwe = "CWE-506"
    strings:
        $discord_webhook = "discord.com/api/webhooks" ascii nocase
        $telegram_bot = "api.telegram.org/bot" ascii nocase
        $slack_hook = "hooks.slack.com/services/" ascii nocase
    condition:
        any of them
}
"#;
