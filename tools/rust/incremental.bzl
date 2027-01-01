"""A Rust toolchain that compiles this project's crates with a persistent incremental cache."""

def _incremental_rust_toolchain_impl(ctx):
    base = ctx.attr.base[platform_common.ToolchainInfo]
    wrapper = ctx.actions.declare_file(ctx.label.name + "_process_wrapper.sh")
    ctx.actions.expand_template(
        template = ctx.file._wrapper,
        output = wrapper,
        substitutions = {"%{process_wrapper}": base.process_wrapper.path},
        is_executable = True,
    )

    # Copy the base toolchain, running our wrapper in place of its process_wrapper. Ours runs the
    # original, so actions need both.
    fields = {name: getattr(base, name) for name in dir(base) if name not in ["to_json", "to_proto"]}
    fields["process_wrapper"] = wrapper
    for name in ["all_files", "compile_files", "support_files"]:
        fields[name] = depset([base.process_wrapper], transitive = [fields[name]])
    return [
        platform_common.ToolchainInfo(**fields),
        ctx.attr.base[platform_common.TemplateVariableInfo],
    ]

incremental_rust_toolchain = rule(
    implementation = _incremental_rust_toolchain_impl,
    attrs = {
        "base": attr.label(mandatory = True, providers = [platform_common.ToolchainInfo]),
        "_wrapper": attr.label(default = ":process_wrapper.sh", allow_single_file = True),
    },
)
