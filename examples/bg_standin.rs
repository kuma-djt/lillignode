//! A stand-in for `claude agents --json --all`: prints the file named by
//! `BG_STANDIN_FILE`, as it is at that moment. With no such file it prints
//! nothing and ends with an error, as a program that cannot list would.
//! A file whose first line is `!slow` makes it wait 15 seconds first, past
//! the time Lillignode waits for an answer.
//!
//! Used by the page check, the browser check and the window check. Never
//! a real Claude Code.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args != ["agents", "--json", "--all"] {
        eprintln!("bg_standin: asked for {args:?}, not agents --json --all");
        std::process::exit(2);
    }
    let Some(path) = std::env::var_os("BG_STANDIN_FILE") else { std::process::exit(1) };
    let Ok(text) = std::fs::read_to_string(path) else { std::process::exit(1) };
    if let Some(rest) = text.strip_prefix("!slow\n") {
        std::thread::sleep(std::time::Duration::from_secs(15));
        print!("{rest}");
        return;
    }
    print!("{text}");
}
