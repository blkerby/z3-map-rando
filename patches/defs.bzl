"""Rules for assembling patches."""

def _assemble_impl(ctx):
    outputs = []
    for src in ctx.files.srcs:
        name = src.basename.removesuffix(".asm")
        output = ctx.actions.declare_file("{}.{}".format(name, ctx.attr.format))

        # Asar creates the ROM that it patches. Only the IPS or symbol file is used.
        rom = ctx.actions.declare_file(name + ".smc")
        args = ctx.actions.args()
        args.add_all(["--fix-checksum=off", "--no-title-check", "--disable-read"])
        if ctx.attr.format == "sym":
            args.add("--symbols=nocash")
            args.add(output, format = "--symbols-path=%s")
        else:
            args.add("--ips", output)
        args.add_all([src, rom])
        ctx.actions.run(
            executable = ctx.executable._asar,
            arguments = [args],
            inputs = [src] + ctx.files.includes,
            outputs = [output, rom],
            mnemonic = "Assemble",
            progress_message = "Assembling %{input}",
        )
        outputs.append(output)
    return [DefaultInfo(files = depset(outputs))]

assemble = rule(
    implementation = _assemble_impl,
    doc = "Assemble each of srcs into a file of the given format, named after it.",
    attrs = {
        "format": attr.string(mandatory = True, values = ["ips", "sym"]),
        "includes": attr.label_list(allow_files = [".inc"], doc = "Files that any of srcs may include."),
        "srcs": attr.label_list(allow_files = [".asm"], mandatory = True),
        "_asar": attr.label(cfg = "exec", default = "//:asar", executable = True),
    },
)
