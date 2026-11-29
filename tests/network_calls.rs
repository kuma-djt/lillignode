//! Every network call in Lillignode's own code is listed in
//! `docs/network-calls.md`. A call found here that is not listed there
//! fails this test, so a new one cannot come in unnoticed; so does a crate
//! for web requests among the dependencies.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// What counts as a network call.
const CALLS: &[&str] = &[
    "TcpStream::connect",
    "TcpListener::bind",
    "listen_alone(",
    "UdpSocket",
    "to_socket_addrs",
    "ToSocketAddrs",
];

/// Crates for web requests: none is allowed.
const WEB_CRATES: &[&str] =
    &["reqwest", "ureq", "hyper", "curl", "isahc", "attohttpc", "surf", "tokio", "native-tls", "rustls"];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// The calls in each file's own code, its tests left out.
fn found() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for entry in fs::read_dir(root().join("src")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        // Read the same whatever the line endings: a checkout on Windows has CRLF.
        let text = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
        let code = text.find("#[cfg(test)]\nmod").map_or(text.as_str(), |at| &text[..at]);
        let name = format!("src/{}", path.file_name().unwrap().to_string_lossy());
        for call in CALLS {
            if code.contains(call) {
                out.insert(format!("{name} {}", call.trim_end_matches('(')));
            }
        }
    }
    out
}

/// The calls the document lists.
fn listed() -> BTreeSet<String> {
    let doc =
        fs::read_to_string(root().join("docs/network-calls.md")).expect("docs/network-calls.md is there");
    doc.lines()
        .filter_map(|l| l.trim().strip_prefix("<!-- allow: ")?.strip_suffix(" -->").map(str::to_string))
        .collect()
}

#[test]
fn every_network_call_in_the_code_is_listed_in_docs_network_calls() {
    let found = found();
    let listed = listed();
    let new: Vec<&String> = found.difference(&listed).collect();
    assert!(
        new.is_empty(),
        "network calls not listed in docs/network-calls.md: {new:?}. Add each to its table and its allow lines."
    );
    let gone: Vec<&String> = listed.difference(&found).collect();
    assert!(gone.is_empty(), "docs/network-calls.md lists calls that are no longer there: {gone:?}");
}

#[test]
fn no_crate_for_web_requests_is_a_dependency() {
    let manifest = fs::read_to_string(root().join("Cargo.toml")).unwrap();
    for line in manifest.lines() {
        let name = line.split(['=', ' ']).next().unwrap_or("").trim();
        assert!(!WEB_CRATES.contains(&name), "Cargo.toml depends on {name}: a crate for web requests");
    }
}
