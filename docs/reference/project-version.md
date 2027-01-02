# Project version

The root [`VERSION`](../../VERSION) file sets the release number for the CLI, web service, frontend, seed metadata, and release packaging. Cargo package versions are independent of the project version. The overworld editor is the exception: it is released separately, and its release number comes from its `editor-v<version>` Git tag, created by the [editor release script](../../scripts/editor-release.sh) (see the [release checklist](release-checklist.md#editor-releases)).

## Release numbering

The first number increments for regular releases. The second increments for hotfixes addressing severe bugs. For example, `7.0` can be followed by `7.1` and `7.2`, then `8.0` for the next regular release.

The [release script](../../scripts/release.sh) sets `VERSION` when creating a release or hotfix. Between releases, development builds use the last release number on the branch as their base. See the [release checklist](release-checklist.md).

## Build versions

The [`project_version`](../../crates/project_version/src/main.rs) program computes the version from `VERSION` and the source commit.

| Source | Reported version | Example |
| --- | --- | --- |
| Commit tagged `v<VERSION>` | `<VERSION>` | `8.0` |
| Other commit | `<VERSION>-dev.<UTC date>.<UTC time>+<short hash>` | `8.0-dev.20261119.193204+1c63b11` |
| No commit metadata | `<VERSION>-dev` | `8.0-dev` |

Development versions sort before the corresponding release. Using the commit timestamp makes the version reproducible across builds of the same commit. Uncommitted changes do not affect the commit timestamp or hash.

## Distribution

Bazel runs it to write `version.txt` (`//crates/project_version:version`), with the commit from [`workspace_status.sh`](../../tools/workspace_status.sh), or `workspace_status.bat` on Windows. The CLI embeds this file, and `frontend/scripts/prepare.js` copies it into the build directory for the website. The server reads it at startup, and the frontend imports it at build time. The generator receives the version from its caller.

CI passes the full commit hash to the frontend build as `VITE_GENERATOR_COMMIT`, so that the About page can link to the source on GitHub, and to the Docker build as the argument `GENERATOR_COMMIT`, which sets `Z3_GENERATOR_COMMIT` for the server.
