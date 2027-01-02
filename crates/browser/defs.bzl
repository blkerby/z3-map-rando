"""The browser package: the WebAssembly module and its JavaScript interface."""

def _wasm_transition_impl(_settings, _attr):
    return {"//command_line_option:platforms": "@rules_rs//rs/platforms:wasm32-unknown-unknown"}

_wasm_transition = transition(
    implementation = _wasm_transition_impl,
    inputs = [],
    outputs = ["//command_line_option:platforms"],
)

def _browser_package_impl(ctx):
    optimize = ctx.var["COMPILATION_MODE"] == "opt"
    package = ctx.actions.declare_directory("browser_unoptimized" if optimize else "browser")
    args = ctx.actions.args()
    args.add("--target", "web")
    args.add("--omit-default-module-path")
    args.add("--out-name", "browser")
    args.add_all("--out-dir", [package], expand_directories = False)
    if not optimize:
        args.add("--debug")  # Check arguments in JavaScript.
    args.add(ctx.file.library)
    ctx.actions.run(
        executable = ctx.executable._wasm_bindgen,
        arguments = [args],
        inputs = [ctx.file.library],
        outputs = [package],
        mnemonic = "BrowserPackage",
        progress_message = "Packaging %{input}",
    )
    if optimize:
        unoptimized = package
        package = ctx.actions.declare_directory("browser")
        ctx.actions.run_shell(
            command = 'cp "$2"/* "$3" && chmod u+w "$3"/* && "$1" "$2/browser_bg.wasm" -o "$3/browser_bg.wasm" -O',
            arguments = [ctx.executable._wasm_opt.path, unoptimized.path, package.path],
            inputs = [unoptimized],
            tools = [ctx.executable._wasm_opt],
            outputs = [package],
            # More threads are slower, since they compete to allocate memory.
            env = {"BINARYEN_CORES": "1"},
            mnemonic = "WasmOpt",
            progress_message = "Optimizing %{output}",
        )
    return [DefaultInfo(files = depset([package]))]

browser_package = rule(
    implementation = _browser_package_impl,
    doc = "Build a library for WebAssembly and package it in `browser`, optimized with wasm-opt in `opt` builds.",
    attrs = {
        "library": attr.label(allow_single_file = [".wasm"], cfg = _wasm_transition, mandatory = True),
        "_wasm_bindgen": attr.label(
            allow_single_file = True,
            cfg = "exec",
            default = "@wasm_bindgen_cli//:wasm-bindgen",
            executable = True,
        ),
        "_wasm_opt": attr.label(
            allow_single_file = True,
            cfg = "exec",
            default = "@binaryen//:bin/wasm-opt",
            executable = True,
        ),
    },
)
