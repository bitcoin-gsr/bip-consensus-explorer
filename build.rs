use std::{
    env, fs,
    path::{Path, PathBuf},
};

/// Writes a manifest that embeds every JSON file of a data directory.
fn embed(directory: &str, manifest: &str) {
    let directory = Path::new(directory);
    println!("cargo:rerun-if-changed={}", directory.display());
    let mut files: Vec<PathBuf> = fs::read_dir(directory)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|extension| extension == "json"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    let entries = files
        .iter()
        .map(|path| {
            let absolute = fs::canonicalize(path).expect("data file must be readable");
            format!("include_str!(r#\"{}\"#)", absolute.display())
        })
        .collect::<Vec<_>>()
        .join(",\n");
    let output = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR must be set")).join(manifest);
    fs::write(output, format!("&[\n{entries}\n]\n")).expect("manifest must be writable");
}

fn main() {
    embed("src/data/research", "research_files.rs");
    embed("src/data/debates", "debate_files.rs");
}
