//! Generate the JavaScript interface of the `browser` crate's WebAssembly module, as `wasm-pack` does for
//! the `web` target.

use anyhow::{Result, bail};
use std::env;
use wasm_bindgen_cli_support::Bindgen;

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [wasm, debug, output_directory] = args.as_slice() else {
        bail!(
            "expected WebAssembly module, whether to check arguments in JavaScript, and output directory"
        );
    };
    Bindgen::new()
        .input_path(wasm)
        .out_name("browser")
        .web(true)?
        .typescript(true)
        .debug(debug.parse()?)
        .generate(output_directory)
}
