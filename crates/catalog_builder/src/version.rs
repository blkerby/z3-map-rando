use anyhow::Result;
use project_version::{Commit, format_version};
use std::{env, fs, path::Path, process::Command};

/// Write the project version to `version.txt` in the output directory. The commit comes from the
/// environment in Docker builds, and otherwise from Git. An unchanged file is not rewritten, so
/// watchers do not see a change.
pub fn write_version(root: &Path, output_directory: &Path) -> Result<()> {
    let commit = if let Ok(hash) = env::var("GENERATOR_COMMIT") {
        match (env::var("GENERATOR_TIMESTAMP"), hash.get(..7)) {
            (Ok(timestamp), Some(short_hash)) => Some(Commit {
                tags: env::var("GENERATOR_TAGS").unwrap_or_default(),
                timestamp,
                short_hash: short_hash.to_owned(),
            }),
            _ => None,
        }
    } else {
        match (
            run_git(root, &["show", "-s", "--format=%ct", "HEAD"]),
            run_git(root, &["rev-parse", "--short", "HEAD"]),
        ) {
            (Some(timestamp), Some(short_hash)) => Some(Commit {
                tags: run_git(root, &["tag", "--points-at", "HEAD"]).unwrap_or_default(),
                timestamp,
                short_hash,
            }),
            _ => None,
        }
    };
    let version = format_version(&fs::read_to_string(root.join("VERSION"))?, commit.as_ref())?;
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
