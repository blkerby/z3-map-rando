//! Write the project version, following the scheme in `docs/reference/project-version.md`, with the commit from
//! the output of `tools/workspace_status.sh`.

use anyhow::{Context, Result, bail};
use chrono::DateTime;
use std::{env, fs};

/// The commit being built.
struct Commit {
    /// Tags of the commit, separated by whitespace.
    tags: String,
    /// Commit time in Unix seconds.
    timestamp: String,
    short_hash: String,
}

/// Format `<VERSION>` for a commit tagged `v<VERSION>`, otherwise
/// `<VERSION>-dev.<commit UTC date>.<commit UTC time>+<short hash>`, or `<VERSION>-dev` without a commit.
fn format_version(release: &str, commit: Option<&Commit>) -> Result<String> {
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

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [release, status, output] = args.as_slice() else {
        bail!("expected VERSION file, workspace status and output");
    };
    let status = fs::read_to_string(status)?;
    let read_status = |name: &str| {
        for line in status.lines() {
            if let Some((key, value)) = line.split_once(' ')
                && key == name
            {
                return value.to_owned();
            }
        }
        String::new()
    };
    let commit = Commit {
        tags: read_status("STABLE_COMMIT_TAGS"),
        timestamp: read_status("STABLE_COMMIT_TIMESTAMP"),
        short_hash: read_status("STABLE_COMMIT_HASH"),
    };
    let commit = if commit.short_hash.is_empty() {
        None
    } else {
        Some(&commit)
    };
    fs::write(
        output,
        format_version(&fs::read_to_string(release)?, commit)?,
    )?;
    Ok(())
}
