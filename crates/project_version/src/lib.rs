//! The project version, following the scheme in `docs/reference/project-version.md`.

use anyhow::{Context, Result};
use chrono::DateTime;

/// The commit being built.
pub struct Commit {
    /// Tags of the commit, separated by whitespace.
    pub tags: String,
    /// Commit time in Unix seconds.
    pub timestamp: String,
    pub short_hash: String,
}

/// Format `<VERSION>` for a commit tagged `v<VERSION>`, otherwise
/// `<VERSION>-dev.<commit UTC date>.<commit UTC time>+<short hash>`, or `<VERSION>-dev` without a commit.
pub fn format_version(release: &str, commit: Option<&Commit>) -> Result<String> {
    let release = release.trim();
    let Some(commit) = commit else {
        return Ok(format!("{release}-dev"));
    };
    let release_tag = format!("v{release}");
    if commit.tags.split_whitespace().any(|tag| tag == release_tag) {
        return Ok(release.to_owned());
    }
    let time = DateTime::from_timestamp_secs(commit.timestamp.parse()?)
        .context("invalid commit timestamp")?;
    Ok(format!(
        "{release}-dev.{}+{}",
        time.format("%Y%m%d.%H%M%S"),
        commit.short_hash
    ))
}
