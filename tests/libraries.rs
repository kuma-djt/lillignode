//! Windows looks for a library asked for by name alone in the current folder
//! and on PATH, after the program's own folder and the system's. The terminal
//! library asks for `conpty.dll` that way, so `main` limits the search before
//! it does anything else. This reads the source; no library is planted.
//!
//!   cargo test --test libraries

#[test]
fn main_limits_where_libraries_are_looked_for_before_anything_else() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join("src").join("main.rs")).unwrap();
    let code: Vec<&str> =
        text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//")).collect();
    let main = code.iter().position(|l| l.starts_with("fn main()")).expect("main");
    assert_eq!(code[main + 1], "#[cfg(windows)]");
    assert_eq!(code[main + 2], "if !only_our_own_libraries() {", "the first thing main does");
    let stops = code[main + 3..].iter().take_while(|l| **l != "}").any(|l| *l == "return ExitCode::FAILURE;");
    assert!(stops, "it goes on without the limit");
    let limit = code.iter().position(|l| l.starts_with("fn only_our_own_libraries()")).expect("the limit");
    let body = code[limit..main].join(" ");
    let call =
        "SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_APPLICATION_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32) != 0";
    assert!(body.contains(call), "only the program's own folder and the system's: {body}");
}
