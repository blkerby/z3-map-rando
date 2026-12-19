#[cfg(not(feature = "check-rom-map"))]
fn main() {}

#[cfg(feature = "check-rom-map")]
fn main() {
    use common_types::SnesAddr;
    use std::{env, fs, path::Path};

    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Entry {
        start: String,
        end: String,
        writers: Vec<String>,
        #[serde(rename = "description")]
        _description: Option<String>,
    }

    let directory = Path::new("../../patches/rom_map");
    let sources = Path::new("../../patches/src");
    println!("cargo:rerun-if-changed={}", directory.display());
    println!("cargo:rerun-if-changed={}", sources.display());
    let mut paths = Vec::new();
    for file in fs::read_dir(directory).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "json") {
            paths.push(path);
        }
    }
    paths.sort();

    // Emit only the data needed by the patcher, without descriptions or JSON parsing at runtime.
    let mut table = String::from("&[\n");
    let mut next = 0;
    for path in paths {
        let entries: Vec<Entry> = serde_json::from_slice(&fs::read(&path).unwrap())
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        for entry in entries {
            let parse = |address: &str| {
                let value = address
                    .strip_prefix('$')
                    .and_then(|s| u32::from_str_radix(s, 16).ok())
                    .unwrap_or_else(|| panic!("{}: invalid address {address}", path.display()));
                let snes = SnesAddr(value);
                assert!(
                    address.len() == 7
                        && value & 0x808000 == 0x808000
                        && path == directory.join(format!("bank_{:02X}.json", snes.get_bank())),
                    "{}: invalid bank or LoROM address {address}",
                    path.display()
                );
                snes.to_pc().0
            };
            let start = parse(&entry.start);
            let end = parse(&entry.end);
            assert!(
                next <= start && start <= end,
                "{}: invalid, overlapping or unsorted range {}-{}",
                path.display(),
                entry.start,
                entry.end
            );
            next = end + 1;
            for writer in &entry.writers {
                if writer.ends_with(".asm") {
                    assert!(
                        sources.join(writer).is_file(),
                        "{}: unknown patch {writer}",
                        path.display()
                    );
                }
            }
            if !entry.writers.is_empty() {
                table.push_str(&format!("({start}, {next}, &{:?}),\n", entry.writers));
            }
        }
    }
    table.push(']');
    fs::write(
        Path::new(&env::var_os("OUT_DIR").unwrap()).join("rom_map.rs"),
        table,
    )
    .unwrap();
}
