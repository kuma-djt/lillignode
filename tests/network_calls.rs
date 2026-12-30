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
    "Command::new(\"curl\")",
    "Command::new(\"git\")",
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
        let code = without_tests(&text);
        let code = code.as_str();
        let name = format!("src/{}", path.file_name().unwrap().to_string_lossy());
        for call in CALLS {
            if code.contains(call) {
                out.insert(format!("{name} {}", call.trim_end_matches('(')));
            }
        }
    }
    out
}

/// The file with each `#[cfg(test)] mod … { … }` taken out, so code placed
/// after the tests is still read. A file whose test module cannot be
/// matched is read whole, so a mistake here can only make the test stricter.
fn without_tests(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("#[cfg(test)]\nmod") {
        out.push_str(&rest[..at]);
        let after = &rest[at..];
        let Some(open) = after.find('{') else { return text.to_string() };
        let Some(end) = block_end(after, open) else { return text.to_string() };
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

/// Where the block opened by the `{` at `open` closes, counting braces
/// outside strings (plain and raw), characters and comments.
fn block_end(text: &str, open: usize) -> Option<usize> {
    let b = text.as_bytes();
    let mut i = open;
    let mut depth = 0usize;
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i = text[i + 2..].find("*/").map(|e| i + 2 + e + 1)?;
            }
            b'r' if matches!(b.get(i + 1), Some(b'"') | Some(b'#')) && !b[i - 1].is_ascii_alphanumeric() => {
                let mut j = i + 1;
                while b.get(j) == Some(&b'#') {
                    j += 1;
                }
                if b.get(j) == Some(&b'"') {
                    let close = format!("\"{}", "#".repeat(j - i - 1));
                    i = text[j + 1..].find(&close).map(|e| j + 1 + e + close.len() - 1)?;
                }
            }
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
            }
            b'\'' => {
                // A character such as '{' or '\'' (not a lifetime such as 'a).
                if b.get(i + 1) == Some(&b'\\') {
                    i = text[i + 3..].find('\'').map(|e| i + 3 + e)?;
                } else if b.get(i + 2) == Some(&b'\'') {
                    i += 2;
                }
            }
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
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
