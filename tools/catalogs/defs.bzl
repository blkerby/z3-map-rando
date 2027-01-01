"""Rules for building catalogs."""

load("@bazel_skylib//rules:common_settings.bzl", "BuildSettingInfo")

def _catalog_impl(ctx):
    output = ctx.actions.declare_file(ctx.label.name + ".bin")
    outputs = [output] + ctx.outputs.extra_outs
    args = ctx.actions.args()
    for argument in ctx.attr.arguments:
        args.add(ctx.expand_location(argument, ctx.attr.srcs))
    args.add_all(ctx.files.listed_srcs)
    args.add(ctx.attr._compression_level[BuildSettingInfo].value)
    args.add_all(outputs)
    default_outputs = [output]
    if ctx.attr.directory:
        directory = ctx.actions.declare_directory(ctx.attr.directory)
        args.add_all([directory], expand_directories = False)
        outputs.append(directory)
        default_outputs.append(directory)
    ctx.actions.run(
        executable = ctx.executable.tool,
        arguments = [args],
        inputs = ctx.files.srcs + ctx.files.listed_srcs,
        outputs = outputs,
        mnemonic = "Catalog",
        progress_message = "Building %{output}",
    )
    return [DefaultInfo(files = depset(default_outputs))]

catalog = rule(
    implementation = _catalog_impl,
    doc = """Run a builder that writes a catalog.

    Its arguments are `arguments`, the paths of `listed_srcs`, the compression level, and the paths
    of the catalog, `extra_outs` and `directory`. Each of `extra_outs` is a target of its own.""",
    attrs = {
        "arguments": attr.string_list(doc = "May use $(location) for a file in srcs."),
        "directory": attr.string(doc = "A directory to write besides the catalog, if any."),
        "extra_outs": attr.output_list(doc = "Files to write besides the catalog."),
        "listed_srcs": attr.label_list(allow_files = True),
        "srcs": attr.label_list(allow_files = True, mandatory = True),
        "tool": attr.label(cfg = "exec", executable = True, mandatory = True),
        "_compression_level": attr.label(default = ":compression_level"),
    },
)
