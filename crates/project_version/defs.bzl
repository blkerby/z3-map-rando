"""The project version."""

def _project_version_impl(ctx):
    output = ctx.actions.declare_file("version.txt")
    args = ctx.actions.args()

    # The output of the workspace status command. This reruns when the commit changes.
    args.add_all([ctx.file.release, ctx.info_file, output])
    ctx.actions.run(
        executable = ctx.executable._tool,
        arguments = [args],
        inputs = [ctx.file.release, ctx.info_file],
        outputs = [output],
        mnemonic = "ProjectVersion",
        progress_message = "Writing %{output}",
    )
    return [DefaultInfo(files = depset([output]))]

project_version = rule(
    implementation = _project_version_impl,
    doc = "Write the version of the commit being built to version.txt.",
    attrs = {
        "release": attr.label(allow_single_file = True, doc = "The release number.", mandatory = True),
        "_tool": attr.label(cfg = "exec", default = ":build_project_version", executable = True),
    },
)
