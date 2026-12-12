use anyhow::{Context, Result};
use chrono::DateTime;
use std::{env, fs, path::Path, process::Command};

/// Write the project version to `version.txt` in the output directory, following the scheme in
/// `docs/reference/project-version.md`: `<VERSION>` for a commit tagged `v<VERSION>`, otherwise
/// `<VERSION>-dev.<commit UTC date>.<commit UTC time>+<short hash>`, or `<VERSION>-dev` without commit metadata.
/// An unchanged file is not rewritten, so watchers do not see a change.
pub fn write_version(root: &Path, output_directory: &Path) -> Result<()> {
    let release = fs::read_to_string(root.join("VERSION"))?.trim().to_owned();
    let (tags, timestamp, hash) = if let Ok(commit) = env::var("GENERATOR_COMMIT") {
        (
            env::var("GENERATOR_TAGS").unwrap_or_default(),
            env::var("GENERATOR_TIMESTAMP").ok(),
            commit.get(..7).map(str::to_owned),
        )
    } else {
        (
            run_git(root, &["tag", "--points-at", "HEAD"]).unwrap_or_default(),
            run_git(root, &["show", "-s", "--format=%ct", "HEAD"]),
            run_git(root, &["rev-parse", "--short", "HEAD"]),
        )
    };
    let mut version = format!("{release}-dev");
    let release_tag = format!("v{release}");
    if tags.split_whitespace().any(|tag| tag == release_tag) {
        version = release;
    } else if let (Some(timestamp), Some(hash)) = (timestamp, hash) {
        let time = DateTime::from_timestamp_secs(timestamp.parse()?)
            .context("invalid commit timestamp")?;
        version = format!("{release}-dev.{}+{hash}", time.format("%Y%m%d.%H%M%S"));
    }
    let path = output_directory.join("version.txt");
    if fs::read_to_string(&path).ok().as_deref() != Some(version.as_str()) {
        fs::write(path, version)?;
    }
    Ok(())
}

/// Run git in the repository, returning its trimmed output, or `None` if it fails.
fn run_git(root: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8(output.stdout).ok()?.trim().to_owned())
}
