// Embed exactly the pinned upstream scripts needed by both native and WASM.
use std::{env, fs, path::PathBuf};
fn main() {
    println!("cargo:rerun-if-changed=../fixtures/decks.tsv");
    let decks = fs::read_to_string("../fixtures/decks.tsv").unwrap();
    let extra = [
        "Make a Stand",
        "Supreme Verdict",
        "Forest",
        "Centaur Courser",
    ];
    let mut bundle = String::from("&[\n");
    for name in decks
        .lines()
        .map(|row| row.split('\t').nth(2).unwrap())
        .chain(extra)
    {
        let stem = name.to_lowercase().replace(' ', "_");
        let script = format!("../vendor/sa/cards/cardsfolder/{}/{stem}.txt", &stem[..1]);
        println!("cargo:rerun-if-changed={script}");
        let source = fs::read_to_string(script).unwrap();
        assert!(source.lines().any(|s| s == format!("Name:{name}")));
        bundle.push_str(&format!("{source:?},\n"));
    }
    bundle.push(']');
    fs::write(
        PathBuf::from(env::var("OUT_DIR").unwrap()).join("scripts.rs"),
        bundle,
    )
    .unwrap();
}
