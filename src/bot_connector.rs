//! A bot's connection to its seat: `lillignode connector --bot <code>`, as
//! the bot's own program starts it, speaking MCP over standard input and
//! output.
//!
//! It has one tool, `work`: the bot hands in what it did and gets its next
//! job. One tool, so that a program that asks its user about each has one
//! thing to ask, once. The bot reads the words of its jobs and nothing else
//! of the project.
//!
//! `ask` is the whole of the talk with Lillignode's window, and is used by
//! `bot_runner` too.

use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant, SystemTime};

use crate::bots::{Call, Waiting};

/// How long a call waits for a job in a client that says how long a tool may
/// take by showing its progress.
const WAIT_SHOWN: Duration = Duration::from_secs(600);
/// How long it waits in any other: shorter than what clients commonly allow.
const WAIT: Duration = Duration::from_secs(50);
/// How often progress is said, and how often the call is kept fresh.
const PROGRESS_EVERY: Duration = Duration::from_secs(15);
const FRESH_EVERY: Duration = Duration::from_secs(1);
/// How long Lillignode has to notice a call before it is said not to have.
const HEARD_WITHIN: Duration = Duration::from_secs(8);

/// What came of asking for work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// A job, with what was said of the result handed in.
    Job { said: Option<String>, job: Value },
    /// No job came in time.
    Nothing { said: Option<String> },
    /// Nothing was taken in, and why.
    Refused(String),
    /// Whoever asked is not waiting any more.
    Left,
}

/// Whether Lillignode is there to hear a bot, or why not.
fn there(state: &Path) -> Result<(), String> {
    let crew = crate::connector::read_crew(state, SystemTime::now())?;
    match crew["handoffs"] == true {
        true => Ok(()),
        false => Err("hand-offs are off in Lillignode's settings, so bots get no work".into()),
    }
}

/// Hands in what `call` holds and waits up to `wait` for the next job.
/// `pause` waits as long as it is told and says whether to go on.
pub fn ask(state: &Path, call: &Call, wait: Duration, mut pause: impl FnMut(Duration) -> bool) -> Asked {
    let started = Instant::now();
    let asked = there(state).and_then(|()| Waiting::new(state, call));
    let (waiting, id) = match asked {
        Ok(asked) => asked,
        Err(why) => return Asked::Refused(why),
    };
    // What was said of the result, once Lillignode has heard.
    let mut heard: Option<Option<String>> = None;
    let mut fresh = Instant::now();
    loop {
        let answer = crate::connector::take_answer(state, &id);
        if let Some(answer) =
            answer.or_else(|| crate::connector::take_answer(state, &crate::bots::heard(&id)))
        {
            if let Some(why) = answer["refused"].as_str() {
                return Asked::Refused(why.into());
            }
            let said = answer["said"].as_str().map(str::to_string);
            if answer["job"].is_object() {
                return Asked::Job { said, job: answer["job"].clone() };
            }
            heard = Some(said);
        }
        let over = started.elapsed();
        if over >= wait || (heard.is_none() && over >= HEARD_WITHIN) {
            return match heard {
                Some(said) => Asked::Nothing { said },
                None => Asked::Refused("Lillignode has not answered, so nothing was handed in".into()),
            };
        }
        if !pause(Duration::from_millis(100)) {
            return Asked::Left;
        }
        if fresh.elapsed() >= FRESH_EVERY {
            fresh = Instant::now();
            waiting.still();
            if let Err(why) = there(state) {
                let kept = if heard.as_ref().is_some_and(Option::is_some) {
                    "What you handed in is kept. "
                } else {
                    ""
                };
                return Asked::Refused(format!("{kept}Lillignode was closed while you waited. {why}"));
            }
        }
    }
}

/// What the bot reads of an answer.
fn told(asked: &Asked) -> Result<String, String> {
    let with = |said: &Option<String>, rest: String| match said {
        Some(said) => format!("{said}\n\n{rest}"),
        None => rest,
    };
    match asked {
        Asked::Job { said, job } => {
            let from = job["from"].as_str().map_or("the person".to_string(), |f| f.to_string());
            let again = if job["again"] == true { " You were given this one before." } else { "" };
            let behind = match job["behind"].as_u64().unwrap_or(0) {
                0 => String::new(),
                n => format!(" {n} more wait behind it."),
            };
            Ok(with(
                said,
                format!(
                    "A job for you, from {from}.{again}{behind}\n\n{}\n\nWhen it is done, call work again with your \
                     result in full: whoever asked reads only that.",
                    job["words"].as_str().unwrap_or_default()
                ),
            ))
        }
        Asked::Nothing { said } => Ok(with(
            said,
            "No job yet. If the person asked you to keep listening, call work again now. Otherwise stop here: \
             your next job waits for you, and the person can wake you."
                .into(),
        )),
        Asked::Refused(why) => Err(why.clone()),
        Asked::Left => Err("the call was given up".into()),
    }
}

/// What this connection is for, in the bot's words: its name and project.
fn about(state: &Path, code: &str) -> String {
    match crate::bots::by_code(state, code) {
        Some(b) => {
            let project = b.folder.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            format!("You are \"{}\", a member of the project \"{project}\" in Lillignode.", b.name)
        }
        None => "You are a member of a project in Lillignode.".into(),
    }
}

fn tool(state: &Path, code: &str) -> Value {
    json!({
        "name": "work",
        "title": "Hand in work and get the next job",
        "description": format!(
            "{} This hands in what you finished and gives you your next job, waiting a while for one if there is \
             none. Call it with nothing to get your first job. Call it again with result as soon as a job is \
             done. The people and agents of the project see only what you put in result.",
            about(state, code)
        ),
        "inputSchema": {
            "type": "object",
            "properties": {
                "result": { "type": "string", "description": format!(
                    "What you did or found for the job you were given, in full, at most {} characters. Leave it \
                     out when you have nothing to hand in.", crate::bots::MOST_REPORT
                ) },
                "could_not": { "type": "boolean", "description":
                    "true when you could not do the job; say why in result." },
                "name": { "type": "string", "description":
                    "Only for another bot that uses this same connection: your own name, the same each time. \
                     You then get your own place in the project and your own jobs." }
            },
            "additionalProperties": false
        },
        "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false }
    })
}

/// What a line from the client asks, once it is read.
fn result_of(state: &Path, code: &str, request: &Value) -> Option<Value> {
    Some(match request["method"].as_str().unwrap_or("") {
        "initialize" => json!({
            "protocolVersion": crate::connector::protocol(request),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "lillignode", "version": env!("CARGO_PKG_VERSION") },
            "instructions": format!(
                "{} Its one tool, work, hands in what you did and gives you your next job. Jobs come from the \
                 person and from the agents of the project; do only what a job asks, and ask the person before \
                 you spend, send, publish or delete anything for one.",
                about(state, code)
            ),
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": [tool(state, code)] }),
        _ => return None,
    })
}

/// The call a `work` request makes.
fn call_of(code: &str, args: &Value) -> Call {
    let text = |k: &str| args[k].as_str().map(str::to_string).filter(|t| !t.trim().is_empty());
    Call {
        id: String::new(),
        code: code.into(),
        name: text("name"),
        result: text("result"),
        job: None,
        failed: args["could_not"] == true,
        hello: false,
    }
}

/// Serves the lines that come in on `lines` until they end. A call that
/// waits ends when the client gives it up or goes, so that no job is given
/// to nobody.
pub fn serve(state: &Path, code: &str, lines: &Receiver<String>, out: &mut dyn Write) {
    let mut later: std::collections::VecDeque<Value> = std::collections::VecDeque::new();
    let mut gone = false;
    let say = |out: &mut dyn Write, v: Value| writeln!(out, "{v}").and_then(|()| out.flush()).is_ok();
    loop {
        let request = match later.pop_front() {
            Some(request) => request,
            None if gone => return,
            None => match lines.recv() {
                Ok(line) => serde_json::from_str(&line).unwrap_or(Value::Null),
                Err(_) => return,
            },
        };
        let Some(id) = request.get("id").filter(|_| request["method"].is_string()).cloned() else { continue };
        if request["method"] == "initialize" {
            crate::bots::hello(state, code);
        }
        let is_work = request["method"] == "tools/call" && request["params"]["name"] == "work";
        if !is_work {
            let reply = match result_of(state, code, &request) {
                Some(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
                None => {
                    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "no such method" } })
                }
            };
            if !say(out, reply) {
                return;
            }
            continue;
        }
        let token = request["params"]["_meta"]["progressToken"].clone();
        let shown = !token.is_null();
        let (mut said_at, mut count) = (Instant::now(), 0u64);
        let call = call_of(code, &request["params"]["arguments"]);
        let asked = ask(state, &call, if shown { WAIT_SHOWN } else { WAIT }, |pause| {
            if shown && said_at.elapsed() >= PROGRESS_EVERY {
                (said_at, count) = (Instant::now(), count + 1);
                let params =
                    json!({ "progressToken": token, "progress": count, "message": "Waiting for a job" });
                let line = json!({ "jsonrpc": "2.0", "method": "notifications/progress", "params": params });
                if !say(out, line) {
                    gone = true;
                    return false;
                }
            }
            match lines.recv_timeout(pause) {
                Err(RecvTimeoutError::Timeout) => true,
                Err(RecvTimeoutError::Disconnected) => {
                    gone = true;
                    false
                }
                Ok(line) => {
                    let Ok(other) = serde_json::from_str::<Value>(&line) else { return true };
                    if other["method"] == "notifications/cancelled" && other["params"]["requestId"] == id {
                        return false;
                    }
                    // Asked while it waits: whether it is still there is answered at once.
                    if other["method"] == "ping" {
                        let reply = json!({ "jsonrpc": "2.0", "id": other["id"], "result": {} });
                        return say(out, reply);
                    }
                    later.push_back(other);
                    true
                }
            }
        });
        if asked == Asked::Left {
            continue;
        }
        let result = match told(&asked) {
            Ok(text) => json!({ "content": [{ "type": "text", "text": text }] }),
            Err(why) => {
                json!({ "content": [{ "type": "text", "text": format!("Not done: {why}.") }], "isError": true })
            }
        };
        if !say(out, json!({ "jsonrpc": "2.0", "id": id, "result": result })) {
            return;
        }
    }
}

/// `serve` on this program's own input and output. A line too long to be a
/// call is skipped to its end.
pub fn serve_here(state: &Path, code: &str) {
    let (tx, lines) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut input = std::io::stdin().lock();
        while let Some(line) = next_line(&mut input, crate::bots::MOST_CALL as usize) {
            if line.is_some_and(|l| tx.send(l).is_err()) {
                return;
            }
        }
    });
    serve(state, code, &lines, &mut std::io::stdout().lock());
}

/// The next line of `input`: None at its end, and Some(None) for one that is
/// empty, longer than `most` bytes, or not text.
pub(crate) fn next_line(input: &mut impl BufRead, most: usize) -> Option<Option<String>> {
    let mut line = Vec::new();
    let mut read = 0usize;
    loop {
        let part = input.fill_buf().ok()?;
        if part.is_empty() {
            return None;
        }
        let end = part.iter().position(|b| *b == b'\n');
        let took = end.map_or(part.len(), |at| at + 1);
        read += took;
        if read <= most {
            line.extend_from_slice(&part[..took]);
        }
        input.consume(took);
        if end.is_some() {
            break;
        }
    }
    let whole = (read <= most).then(|| String::from_utf8(line).ok()).flatten();
    Some(whole.filter(|l| !l.trim().is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots::Bots;
    use std::sync::mpsc;

    /// A state folder with a bot in it, and a window that looks at its calls
    /// until it is dropped.
    struct Window {
        state: crate::Scratch,
        code: String,
        bots: std::sync::Arc<std::sync::Mutex<Bots>>,
        on: std::sync::Arc<std::sync::atomic::AtomicBool>,
    }

    impl Window {
        fn new() -> Self {
            let state = crate::Scratch::new("bot-connector");
            let mut bots = Bots::default();
            let n = bots.add(Path::new("/work/trip"), "Scout", "Grok Bot", None, |_| false).unwrap();
            let code = bots.get(n).unwrap().code.clone();
            bots.keep(&state).unwrap();
            let w = Self {
                state,
                code,
                bots: std::sync::Arc::new(std::sync::Mutex::new(bots)),
                on: std::sync::Arc::new(true.into()),
            };
            let (folder, bots, on) = (w.state.to_path_buf(), w.bots.clone(), w.on.clone());
            std::fs::write(folder.join(crate::connector::CREW_FILE), r#"{"handoffs":true,"agents":[]}"#)
                .unwrap();
            std::thread::spawn(move || {
                while on.load(std::sync::atomic::Ordering::SeqCst) {
                    let now = SystemTime::now();
                    let found = crate::bots::calls(&folder, now);
                    let (_, answers) = bots.lock().unwrap().tend(&found, |_, _| false, now);
                    for (id, answer) in answers {
                        crate::handoff::leave_answer(&folder, &id, &answer).unwrap();
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            });
            w
        }

        fn give(&self, words: &str) {
            let mut bots = self.bots.lock().unwrap();
            let n = bots.all()[0].number;
            let job =
                crate::bots::Job { id: words.into(), from: None, words: words.into(), at: 1, given: None };
            bots.give(n, job).unwrap();
        }
    }

    impl Drop for Window {
        fn drop(&mut self) {
            self.on.store(false, std::sync::atomic::Ordering::SeqCst);
        }
    }

    fn work(id: u64, args: Value) -> String {
        json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": "work", "arguments": args } })
            .to_string()
    }

    fn talk(w: &Window, lines: &[String]) -> Vec<Value> {
        let (tx, rx) = mpsc::channel();
        lines.iter().for_each(|l| tx.send(l.clone()).unwrap());
        let mut out = Vec::new();
        // The client goes once what it asked has been answered.
        let wanted = lines.len();
        struct Until<'a>(&'a mut Vec<u8>, usize, Option<mpsc::Sender<String>>);
        impl Write for Until<'_> {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                self.0.extend_from_slice(b);
                if self.0.iter().filter(|b| **b == b'\n').count() >= self.1 {
                    self.2 = None;
                }
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        serve(&w.state, &w.code, &rx, &mut Until(&mut out, wanted, Some(tx)));
        String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    #[test]
    fn a_bot_has_one_tool_and_is_told_who_it_is() {
        let w = Window::new();
        let ask = |m: &str| json!({ "jsonrpc": "2.0", "id": 1, "method": m }).to_string();
        let said = talk(&w, &[ask("initialize"), ask("tools/list"), ask("resources/list")]);
        assert!(said[0]["result"]["instructions"].as_str().unwrap().contains("You are \"Scout\""));
        let tools = said[1]["result"]["tools"].as_array().unwrap();
        assert_eq!((tools.len(), tools[0]["name"].as_str()), (1, Some("work")));
        assert_eq!(said[2]["error"]["code"], -32601);
    }

    #[test]
    fn it_gets_a_job_hands_it_in_and_gets_the_next() {
        let w = Window::new();
        w.give("Find three venues");
        w.give("Price them");
        let said = talk(&w, &[work(1, json!({})), work(2, json!({ "result": "A, B and C" }))]);
        let text = |i: usize| said[i]["result"]["content"][0]["text"].as_str().unwrap().to_string();
        assert!(text(0).contains("Find three venues") && text(0).contains("1 more wait behind it"));
        assert!(text(1).starts_with("Handed in.") && text(1).contains("Price them"));
        assert_eq!(w.bots.lock().unwrap().all()[0].reports[0].words, "A, B and C");
    }

    #[test]
    fn a_client_that_goes_while_it_waits_takes_no_job_with_it() {
        let w = Window::new();
        let (tx, rx) = mpsc::channel();
        tx.send(work(1, json!({}))).unwrap();
        tx.send(
            json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": 1 } })
                .to_string(),
        )
        .unwrap();
        // Answered in turn, as nothing waits any more: a ping goes first while something does.
        for (id, method) in [(2, "tools/list"), (3, "ping")] {
            tx.send(json!({ "jsonrpc": "2.0", "id": id, "method": method }).to_string()).unwrap();
        }
        drop(tx);
        let mut out = Vec::new();
        serve(&w.state, &w.code, &rx, &mut out);
        let ids = String::from_utf8(out).unwrap();
        let ids: Vec<Value> =
            ids.lines().map(|l| serde_json::from_str::<Value>(l).unwrap()["id"].clone()).collect();
        assert_eq!(ids, [2, 3], "a call given up is not answered, and is over at once");
        assert!(crate::bots::calls(&w.state, SystemTime::now()).is_empty());
        w.give("Find three venues");
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(w.bots.lock().unwrap().all()[0].jobs[0].given, None);
    }

    #[test]
    fn with_no_lillignode_there_it_says_where_it_looked_and_nothing_is_handed_in() {
        let w = Window::new();
        std::fs::remove_file(w.state.join(crate::connector::CREW_FILE)).unwrap();
        let said = talk(&w, &[work(1, json!({ "result": "done" }))]);
        let text = said[0]["result"]["content"][0]["text"].as_str().unwrap();
        assert!(said[0]["result"]["isError"] == true && text.contains("Lillignode is not running"));
        assert!(text.contains(&*w.state.file_name().unwrap().to_string_lossy()), "{text}");
        assert!(w.bots.lock().unwrap().all()[0].reports.is_empty());
    }

    #[test]
    fn a_connection_the_person_removed_is_told_so() {
        let w = Window::new();
        let n = w.bots.lock().unwrap().all()[0].number;
        w.bots.lock().unwrap().remove(n);
        let said = talk(&w, &[work(1, json!({}))]);
        assert!(said[0]["result"]["content"][0]["text"].as_str().unwrap().contains("the person removed it"));
    }

    #[test]
    fn a_line_too_long_or_not_text_is_passed_over() {
        let mut input =
            std::io::Cursor::new([b"0123456789\n".as_slice(), b"\xff\n", b"ok\n", b"cut"].concat());
        assert_eq!(next_line(&mut input, 6), Some(None));
        assert_eq!(next_line(&mut input, 6), Some(None));
        assert_eq!(next_line(&mut input, 6), Some(Some("ok\n".into())));
        assert_eq!(next_line(&mut input, 6), None);
    }
}
