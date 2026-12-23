//! A fact `docs/design/layers-desktop.md` relies on (ledger #5206): after the reader joins a
//! public feed and reads it, its config home holds its certificate and its key and nothing else,
//! and no file there holds any entry's text. Entry text lives in memory only. The layer host
//! is a LOCAL one in this process, never the live edge.
#![cfg(not(target_arch = "wasm32"))]

mod common;
use common::{host, publish, reader, Scratch};

fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, out);
        } else {
            out.push(path);
        }
    }
}

#[test]
fn reading_a_feed_writes_no_entry_text_to_the_config_home() {
    let local = host();
    let (title, body) = (
        "Marker-title-5206",
        "Marker body text 5206, held in memory only.",
    );
    publish(&local, title, body);
    let scratch = Scratch::new("home-privacy");
    let home = scratch.0.join("reader");
    let reader = reader(&local, &home);
    reader.join().expect("the public join");
    let entries = reader.entries("news").expect("the feed reads");
    assert_eq!(entries[0].title.as_deref(), Some(title));

    let mut written = Vec::new();
    files(&home, &mut written);
    let mut names: Vec<_> = written
        .iter()
        .map(|p| p.strip_prefix(&home).unwrap().display().to_string())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["client.crt", "client.key"],
        "the config home holds only the identity"
    );
    for path in &written {
        let bytes = std::fs::read(path).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(
            !text.contains("Marker"),
            "{} holds entry text",
            path.display()
        );
    }
}
