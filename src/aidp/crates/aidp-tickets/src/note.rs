//! Ticket note format: parse/render with unknown-key preservation (vision
//! §5.1 of `docs/plans/ticket-autopilot/00-vision-et-architecture.md`).
//!
//! A note is a YAML frontmatter block (`---` … `---`) whose first key is
//! `aidp: ticket`, followed by a human Markdown body. [`parse`] and
//! [`render`] are pure string functions: no filesystem I/O, and neither calls
//! `Ticket::recompute_derived` — the store owns that.
//!
//! The frontmatter is parsed into a full [`serde_yaml::Mapping`] first, then
//! projected: keys [`crate::model::Ticket`] knows go into the `Ticket`,
//! everything else is kept, in its original order, in [`ParsedNote::extra`]
//! and rendered back verbatim. This is deliberate (see the module's task
//! notes): a hand-rolled scan of a few known keys would silently drop
//! anything it doesn't recognise, and preserving unknown keys is an
//! acceptance criterion of this lot.

use crate::model::Ticket;
use crate::models::constants::github::NOTES_LOCALES_HEADING;
use crate::safe_name;
use aidp_util::text::split_frontmatter;
use anyhow::Context;
use chrono::{DateTime, SecondsFormat, Utc};

/// The frontmatter keys [`crate::model::Ticket`] knows about, i.e. everything
/// that is projected out of the parsed mapping rather than kept in
/// [`ParsedNote::extra`]. Mirrors `Ticket`'s own field order. `aidp` is
/// handled separately (it is the note's format marker, not a `Ticket` field
/// and not an unknown key either).
const KNOWN_KEYS: &[&str] = &[
    "key",
    "source",
    "type",
    "summary",
    "status",
    "priority",
    "priority_rank",
    "service",
    "template",
    "track",
    "route",
    "flow",
    "labels",
    "components",
    "epic",
    "assignee",
    "milestone",
    "created",
    "updated",
    "github",
    "autopilot",
    "tags",
];

/// A ticket note, split into what [`crate::model::Ticket`] knows and what it
/// doesn't.
#[derive(Debug)]
pub struct ParsedNote {
    pub ticket: crate::model::Ticket,
    /// Everything after the closing `---`, exactly as it appeared — no
    /// reordering, trimming or reflowing.
    pub body: String,
    /// Frontmatter keys `Ticket` has no field for (e.g. a newer `aidp`'s
    /// field this build doesn't know, or a human's hand-added key), in their
    /// original order. [`render`] writes them back after the known fields.
    pub extra: serde_yaml::Mapping,
}

/// Parse a ticket note's text into its [`Ticket`], body and unknown
/// frontmatter keys.
///
/// `text` is normalised first ([`normalise_body`]: a leading BOM stripped,
/// `\r\n`/lone `\r` folded to `\n`), so a note that passed through a Windows
/// editor or a PowerShell pipe still parses and still comes back as LF-only.
///
/// The frontmatter is the *first* `---` … `---` block only: a `---` line
/// appearing later — e.g. a YAML example fenced inside the body — is left
/// alone as ordinary body text, because parsing stops at the first closing
/// delimiter it finds.
///
/// Fails if the file doesn't open with `---`, if the frontmatter is never
/// closed, if it doesn't parse as a YAML mapping, if its `aidp` key is
/// anything other than the literal string `ticket` (including absent), or
/// if the projected `Ticket`'s `key` or `service` is not a single safe path
/// component ([`safe_name::check`]) — these are all reported as a clear
/// `anyhow` error, never a panic.
///
/// That last check is what closes the path-traversal hole a hand-edited
/// note can otherwise open: a frontmatter carrying `key: "../../escaped"` or
/// `service: "../.."` would, without it, parse successfully and later let
/// `TicketStore::save` write a ticket under a hostile key or service. Every caller of this
/// function already treats a parse failure as "skip this one note, keep
/// going" ([`crate::store`]'s `collect_notes` reports it on stderr and moves
/// on; `list` still succeeds) — never let this particular failure become an
/// exception to that, e.g. by softening it into a warning: a poisoned note
/// must disappear from every listing, not merely log louder.
pub fn parse(text: &str) -> anyhow::Result<ParsedNote> {
    let normalised = normalise_body(text);

    let (yaml_str, body) = split_frontmatter(&normalised).ok_or_else(|| {
        anyhow::anyhow!(
            "not an aidp ticket note: expected a frontmatter opened and closed by a `---` delimiter"
        )
    })?;

    let value: serde_yaml::Value =
        serde_yaml::from_str(yaml_str).context("failed to parse ticket frontmatter as YAML")?;
    let mapping = match value {
        serde_yaml::Value::Mapping(m) => m,
        serde_yaml::Value::Null => serde_yaml::Mapping::new(),
        other => anyhow::bail!(
            "not an aidp ticket note: frontmatter must be a YAML mapping, found {}",
            yaml_type_name(&other)
        ),
    };

    match mapping.get("aidp") {
        Some(serde_yaml::Value::String(s)) if s == "ticket" => {}
        Some(other) => anyhow::bail!(
            "not an aidp ticket note: `aidp:` is `{}`, expected `ticket`",
            yaml_scalar_display(other)
        ),
        None => {
            anyhow::bail!("not an aidp ticket note: missing the `aidp: ticket` frontmatter key")
        }
    }

    let mut known = serde_yaml::Mapping::new();
    let mut extra = serde_yaml::Mapping::new();
    for (k, v) in mapping {
        let is_aidp_marker = matches!(&k, serde_yaml::Value::String(s) if s == "aidp");
        if is_aidp_marker {
            continue;
        }
        let is_known =
            matches!(&k, serde_yaml::Value::String(s) if KNOWN_KEYS.contains(&s.as_str()));
        if is_known {
            known.insert(k, v);
        } else {
            extra.insert(k, v);
        }
    }

    let ticket: Ticket = serde_yaml::from_value(serde_yaml::Value::Mapping(known))
        .context("failed to deserialize ticket fields from frontmatter")?;

    safe_name::check("key", &ticket.key)?;
    safe_name::check("service", &ticket.service)?;

    Ok(ParsedNote {
        ticket,
        body: body.to_string(),
        extra,
    })
}

/// Rebuild a ticket note from its parts.
///
/// The frontmatter is fully rewritten every time — this is never a
/// byte-preserving patch of some prior version. `aidp: ticket` is always the
/// first key. Every known [`Ticket`] field comes next, in the struct's own
/// declaration order (matching vision §5.1): reflected out of `ticket` via
/// `serde_yaml` rather than hand-listed here, so a field added to
/// [`crate::model`] later shows up for free, exactly like `Ticket`'s own doc
/// comments describe for the store layer. `created`, `updated`,
/// `autopilot.queued_at`, `autopilot.started_at` and `github.synced_at` are then
/// patched to the exact `SecondsFormat::Secs` RFC3339 form vision §5.1 uses
/// (`2026-09-10T08:12:00Z`) — chrono's default `Serialize` keeps sub-second
/// precision when a timestamp has any, which would otherwise leak through.
/// `extra`'s keys are appended last, in their original order.
///
/// `body` is emitted exactly as given, byte for byte: this function never
/// reorders, trims or reflows it. The returned string ends with exactly one
/// trailing `\n`.
pub fn render(ticket: &Ticket, body: &str, extra: &serde_yaml::Mapping) -> String {
    let mut ticket_mapping = match serde_yaml::to_value(ticket) {
        Ok(serde_yaml::Value::Mapping(m)) => m,
        _ => unreachable!("Ticket always serialises to a YAML mapping"),
    };

    #[expect(
        clippy::disallowed_methods,
        reason = "the note frontmatter keeps whole seconds"
    )]
    let secs = |dt: DateTime<Utc>| dt.to_rfc3339_opts(SecondsFormat::Secs, true);
    ticket_mapping.insert(
        serde_yaml::Value::String("created".to_string()),
        serde_yaml::Value::String(secs(ticket.created)),
    );
    ticket_mapping.insert(
        serde_yaml::Value::String("updated".to_string()),
        serde_yaml::Value::String(secs(ticket.updated)),
    );
    if let Some(serde_yaml::Value::Mapping(autopilot)) = ticket_mapping.get_mut("autopilot") {
        if let Some(dt) = ticket.autopilot.queued_at {
            autopilot.insert(
                serde_yaml::Value::String("queued_at".to_string()),
                serde_yaml::Value::String(secs(dt)),
            );
        }
        if let Some(dt) = ticket.autopilot.started_at {
            autopilot.insert(
                serde_yaml::Value::String("started_at".to_string()),
                serde_yaml::Value::String(secs(dt)),
            );
        }
    }
    if let Some(serde_yaml::Value::Mapping(github_map)) = ticket_mapping.get_mut("github") {
        if let Some(dt) = ticket.github.as_ref().and_then(|g| g.synced_at) {
            github_map.insert(
                serde_yaml::Value::String("synced_at".to_string()),
                serde_yaml::Value::String(secs(dt)),
            );
        }
    }

    let mut frontmatter = serde_yaml::Mapping::new();
    frontmatter.insert(
        serde_yaml::Value::String("aidp".to_string()),
        serde_yaml::Value::String("ticket".to_string()),
    );
    for (k, v) in ticket_mapping {
        frontmatter.insert(k, v);
    }
    for (k, v) in extra {
        frontmatter.insert(k.clone(), v.clone());
    }

    let yaml = serde_yaml::to_string(&serde_yaml::Value::Mapping(frontmatter))
        .expect("a Mapping of Values always serialises to YAML");
    // Defensive: some serde_yaml configurations emit a leading `---` document
    // marker of their own. Strip it so we control the delimiter ourselves and
    // never end up with two.
    let yaml = yaml.strip_prefix("---\n").unwrap_or(&yaml);
    let yaml = yaml.trim_end_matches('\n');

    let mut out = String::with_capacity(yaml.len() + body.len() + 16);
    out.push_str("---\n");
    out.push_str(yaml);
    out.push('\n');
    out.push_str("---\n");
    out.push_str(body);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// Normalise line endings to `\n` and strip a leading UTF-8 BOM.
///
/// [`parse`] applies this to a whole note's text on ingestion. It is also
/// exposed for the CLI to run independently over `--body`, `--body-file` and
/// `--stdin` content before it ever reaches this crate — without it, a body
/// typed on Windows or piped from PowerShell carries `\r\n` all the way into
/// the note, and the "UTF-8 without BOM, LF endings" acceptance criterion is
/// false on the very first real use.
pub fn normalise_body(input: &str) -> String {
    let input = aidp_util::text::strip_bom(input);
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            out.push('\n');
        } else {
            out.push(c);
        }
    }
    out
}

/// The body `aidp ticket new` writes when no `--body`, `--body-file` or piped
/// stdin content is supplied — vision §5.1's template: an H1 title, then the
/// French level-2 sections `## 🎯 Objectif`, `## 🔧 Impacts techniques`,
/// `## ✅ Critères d'acceptation`, then `## Notes locales`.
///
/// Note for future readers: the `create-ticket` skill uses an **English**
/// `###`/`####`-heading variant of this same shape (Objective / Technical
/// impacts / Acceptance criteria, one level deeper). This lot deliberately
/// follows the vision document instead — it is the more recent decision, and
/// it is the shape `discover_prompt` actually consumes in this repo.
pub fn default_body(key: &str, summary: &str) -> String {
    let title = title_line(key, summary);
    format!(
        "{title}\n\n\
        ## 🎯 Objectif\n\n\
        ## 🔧 Impacts techniques\n\n\
        ## ✅ Critères d'acceptation\n\n\
        {NOTES_LOCALES_HEADING}\n"
    )
}

/// The H1 line that opens a ticket body.
pub(crate) fn title_line(key: &str, summary: &str) -> String {
    format!("# {key} - {summary}")
}

fn yaml_type_name(v: &serde_yaml::Value) -> &'static str {
    match v {
        serde_yaml::Value::Null => "null",
        serde_yaml::Value::Bool(_) => "a bool",
        serde_yaml::Value::Number(_) => "a number",
        serde_yaml::Value::String(_) => "a string",
        serde_yaml::Value::Sequence(_) => "a sequence",
        serde_yaml::Value::Mapping(_) => "a mapping",
        serde_yaml::Value::Tagged(_) => "a tagged value",
    }
}

fn yaml_scalar_display(v: &serde_yaml::Value) -> String {
    serde_yaml::to_string(v)
        .unwrap_or_default()
        .trim()
        .to_string()
}

#[cfg(test)]
#[path = "../tests/unit/note_tests.rs"]
mod tests;
