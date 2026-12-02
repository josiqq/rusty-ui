// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

use std::path::{Path, PathBuf};

fn main() {
    theme_presets();
}

/// Embed every built-in preset (`assets/presets/<id>.json`) as a static `(&str, &str)` table.
fn theme_presets() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR must be set");
    let dir = Path::new(&manifest_dir).join("assets/presets");
    println!("cargo:rerun-if-changed={}", dir.display());

    let mut entries: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|ext| ext == "json"))
                .collect()
        })
        .unwrap_or_default();
    entries.sort();

    let mut out = String::from("&[\n");
    for path in entries {
        println!("cargo:rerun-if-changed={}", path.display());
        let id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .expect("preset filename must be valid UTF-8");
        assert!(
            !id.is_empty()
                && id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
            "preset filename '{id}.json' must be lowercase kebab-case"
        );
        out += &format!("    ({id:?}, include_str!({:?})),\n", path.display().to_string());
    }
    out += "]\n";

    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR must be set");
    std::fs::write(Path::new(&out_dir).join("theme_presets.rs"), out)
        .expect("failed to write OUT_DIR/theme_presets.rs");
}
