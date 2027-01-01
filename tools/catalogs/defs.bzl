"""Rules for building catalogs."""

load("@bazel_skylib//rules:common_settings.bzl", "BuildSettingInfo")

def _catalog_impl(ctx):
    output = ctx.actions.declare_file(ctx.label.name + ".bin")
    args = ctx.actions.args()
    for argument in ctx.attr.arguments:
        args.add(ctx.expand_location(argument, ctx.attr.srcs))
    args.add(ctx.attr._compression_level[BuildSettingInfo].value)
    args.add(output)
    ctx.actions.run(
        executable = ctx.executable.tool,
        arguments = [args],
        inputs = ctx.files.srcs,
        outputs = [output],
        mnemonic = "Catalog",
        progress_message = "Building %{output}",
    )
    return [DefaultInfo(files = depset([output]))]

catalog = rule(
    implementation = _catalog_impl,
    doc = "Run a builder with the given arguments, followed by the compression level and output path.",
    attrs = {
        "arguments": attr.string_list(doc = "May use $(location) for a file in srcs."),
        "srcs": attr.label_list(allow_files = True, mandatory = True),
        "tool": attr.label(cfg = "exec", executable = True, mandatory = True),
        "_compression_level": attr.label(default = ":compression_level"),
    },
)
