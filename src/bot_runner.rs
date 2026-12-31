//! Bots Lillignode starts itself: programs that speak the Agent Client
//! Protocol (JSON-RPC, a message a line, over standard input and output).
//!
//! Each has a thread that asks for work the way any bot does (see
//! `bot_connector::ask`). The program is started with its first job, in the
//! project's folder, and stays for the next. Something it wants permission
//! for becomes a card for the person, and waits. It ends when the bot is
//! removed or Lillignode closes.

use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::bot_connector::{ask, Asked};
use crate::bots::{Bot, BotKind, Call};

/// How long a program has to answer that it is there.
const START_WITHIN: Duration = Duration::from_secs(90);
/// How long until a program that could not be found, or a Lillignode that
/// gives no work, is tried again.
const AGAIN_AFTER: Duration = Duration::from_secs(5);
/// The longest line read from a program, in bytes.
const MOST_LINE: usize = 8 * 1024 * 1024;

/// What runs one bot. Dropping it ends the bot's program.
pub struct Runner {
    stop: Arc<AtomicBool>,
    child: Arc<Mutex<Option<Child>>>,
    trouble: Arc<Mutex<Option<String>>>,
}

impl Runner {
    pub fn start(state: &Path, bot: &Bot, kind: &'static BotKind, withheld: Vec<String>) -> Self {
        let runner = Self { stop: Arc::default(), child: Arc::default(), trouble: Arc::default() };
        let mut work = Work {
            state: state.to_path_buf(),
            folder: bot.folder.clone(),
            code: bot.code.clone(),
            label: format!("{} ({})", bot.name, kind.name),
            kind,
            withheld,
            stop: runner.stop.clone(),
            child: runner.child.clone(),
            trouble: runner.trouble.clone(),
            open: None,
        };
        std::thread::spawn(move || work.run());
        runner
    }

    /// Why the bot cannot work just now.
    pub fn trouble(&self) -> Option<String> {
        self.trouble.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        end(&self.child);
    }
}

fn end(child: &Mutex<Option<Child>>) {
    if let Some(mut child) = child.lock().unwrap_or_else(PoisonError::into_inner).take() {
        crate::agent_settings::stop_tree(&mut child);
    }
}

/// A program that was started, and the conversation it has.
struct Open {
    write: ChildStdin,
    lines: Receiver<String>,
    session: String,
}

struct Work {
    state: PathBuf,
    folder: PathBuf,
    code: String,
    label: String,
    kind: &'static BotKind,
    withheld: Vec<String>,
    stop: Arc<AtomicBool>,
    child: Arc<Mutex<Option<Child>>>,
    trouble: Arc<Mutex<Option<String>>>,
    open: Option<Open>,
}

impl Work {
    fn run(&mut self) {
        let mut call = Call { code: self.code.clone(), ..Call::default() };
        while !self.stopped() {
            let Some(program) = self.program() else {
                self.wait(AGAIN_AFTER);
                continue;
            };
            let stop = self.stop.clone();
            let asked = ask(&self.state, &call, Duration::from_secs(600), |pause| {
                std::thread::sleep(pause);
                !stop.load(Ordering::SeqCst)
            });
            match asked {
                Asked::Job { job, .. } => {
                    let done = self.job(&program, job["words"].as_str().unwrap_or_default());
                    if done.is_err() {
                        // It may have been stopped halfway: the next job gets a new one.
                        self.open = None;
                        end(&self.child);
                    }
                    let failed = done.is_err();
                    call.result = Some(done.unwrap_or_else(|why| why));
                    call.failed = failed;
                    call.job = job["id"].as_str().map(str::to_string);
                }
                Asked::Nothing { .. } => (call.result, call.failed, call.job) = (None, false, None),
                // What it hands in is kept here and tried again.
                Asked::Refused(_) => self.wait(AGAIN_AFTER),
                Asked::Left => return,
            }
        }
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    fn wait(&self, long: Duration) {
        let end = Instant::now() + long;
        while Instant::now() < end && !self.stopped() {
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// The bot's program on this computer; said on its seat when there is none.
    fn program(&self) -> Option<PathBuf> {
        let command = self.kind.starts.first()?;
        let found = crate::local::resolve_program(command).map(|(program, _)| program);
        let why = found.is_none().then(|| format!("{command} was not found on this computer"));
        *self.trouble.lock().unwrap_or_else(PoisonError::into_inner) = why;
        found
    }

    /// Has the program do a job: what it answered, or why it did not.
    fn job(&mut self, program: &Path, words: &str) -> Result<String, String> {
        let mut open = match self.open.take() {
            Some(open) => open,
            None => self.start(program)?,
        };
        let (state, label, stop) = (self.state.clone(), self.label.clone(), self.stop.clone());
        let mut permit =
            |what: &str, options: &[String]| ask_the_person(&state, &label, what, options, &stop);
        let mut talk = Talk {
            write: &mut open.write,
            lines: &open.lines,
            stop: &self.stop,
            permit: &mut permit,
            last: 9,
        };
        let answered = talk.prompt(&open.session, words)?;
        self.open = Some(open);
        Ok(answered)
    }

    fn start(&self, program: &Path) -> Result<Open, String> {
        let name = self.kind.name;
        let mut run = Command::new(program);
        run.args(&self.kind.starts[1..]).current_dir(&self.folder);
        crate::private::as_an_agent(&mut run, &self.withheld);
        run.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut run, 0x0800_0000); // no window
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut run, 0);
        let mut child = run.spawn().map_err(|e| format!("{name} could not be started ({e})"))?;
        let (write, read) = (child.stdin.take(), child.stdout.take());
        {
            // Stopped in between: `end` has looked already and will not again.
            let mut held = self.child.lock().unwrap_or_else(PoisonError::into_inner);
            if self.stopped() {
                crate::agent_settings::stop_tree(&mut child);
                return Err("it was stopped".into());
            }
            *held = Some(child);
        }
        let (Some(mut write), Some(read)) = (write, read) else {
            return Err(format!("{name} could not be talked to"));
        };
        let (tx, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut read = std::io::BufReader::new(read);
            while let Some(line) = crate::bot_connector::next_line(&mut read, MOST_LINE) {
                if line.is_some_and(|l| tx.send(l).is_err()) {
                    return;
                }
            }
        });
        let mut nothing = |_: &str, _: &[String]| None;
        let mut talk =
            Talk { write: &mut write, lines: &lines, stop: &self.stop, permit: &mut nothing, last: 0 };
        let session = talk.begin(&self.folder).map_err(|why| match why.contains("sign") {
            true => why,
            false => format!("{name} did not start: {why}"),
        })?;
        Ok(Open { write, lines, session })
    }
}

/// Puts what a bot wants to do on a card, and waits for the person: which
/// option they chose, or none if they put the card away.
fn ask_the_person(
    state: &Path,
    label: &str,
    what: &str,
    options: &[String],
    stop: &AtomicBool,
) -> Option<usize> {
    let extra = json!({ "options": options, "wait": true });
    let words = format!("Question: {label} asks to go on\n\n{what}");
    let raised = crate::handoff::checked_extra(&extra).and_then(|x| {
        Ok((crate::handoff::propose_with(state, "you", Some(label), None, &words, Some(&x))?, x))
    });
    let (file, extra) = raised.ok()?;
    let id = file.file_stem()?.to_string_lossy().to_string();
    while !stop.load(Ordering::SeqCst) {
        if let Some(answer) = crate::connector::take_answer(state, &id) {
            return extra["options"].as_array()?.iter().position(|o| *o == answer["choice"]);
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    None
}

/// A conversation with a program that speaks the Agent Client Protocol.
struct Talk<'a> {
    write: &'a mut dyn Write,
    lines: &'a Receiver<String>,
    stop: &'a AtomicBool,
    /// Asks the person whether something may be done: the option they chose.
    permit: &'a mut dyn FnMut(&str, &[String]) -> Option<usize>,
    /// The number of the last request made.
    last: u64,
}

/// What a program said in one turn: all of it, and what came after the last
/// thing it did, which is its answer.
#[derive(Default)]
struct Said {
    all: String,
    answer: String,
}

impl Said {
    fn hear(&mut self, update: &Value) {
        match update["sessionUpdate"].as_str() {
            Some("agent_message_chunk") => {
                let text = update["content"]["text"].as_str().unwrap_or_default();
                self.all.push_str(text);
                self.answer.push_str(text);
            }
            Some("tool_call") => {
                self.all.push('\n');
                self.answer.clear();
            }
            _ => {}
        }
    }
}

impl Talk<'_> {
    /// Says hello and opens a conversation in `folder`: its id.
    fn begin(&mut self, folder: &Path) -> Result<String, String> {
        let hello = json!({
            "protocolVersion": 1,
            "clientCapabilities": { "fs": { "readTextFile": false, "writeTextFile": false }, "terminal": false },
            "clientInfo": { "name": "lillignode", "title": "Lillignode", "version": env!("CARGO_PKG_VERSION") },
        });
        let mut said = Said::default();
        self.call("initialize", hello, Some(START_WITHIN), &mut said)?;
        let open = json!({ "cwd": folder, "mcpServers": [] });
        let opened = self.call("session/new", open, Some(START_WITHIN), &mut said)?;
        opened["sessionId"].as_str().map(str::to_string).ok_or_else(|| "it opened no conversation".into())
    }

    /// Gives it a job, and waits for as long as it takes.
    fn prompt(&mut self, session: &str, words: &str) -> Result<String, String> {
        let ask = json!({ "sessionId": session, "prompt": [{ "type": "text", "text": words }] });
        let mut said = Said::default();
        let ended = self.call("session/prompt", ask, None, &mut said)?;
        let text = if said.answer.trim().is_empty() { said.all } else { said.answer };
        let text = text.trim();
        match ended["stopReason"].as_str() {
            Some("end_turn") | None if text.is_empty() => Err("it finished and said nothing".into()),
            Some("end_turn") | None => Ok(text.to_string()),
            Some(why) => Err(format!("it stopped before it was done ({why}). {text}").trim().to_string()),
        }
    }

    fn say(&mut self, message: Value) -> Result<(), String> {
        writeln!(self.write, "{message}")
            .and_then(|()| self.write.flush())
            .map_err(|_| "its program has stopped".into())
    }

    /// Makes a request and hears everything until its answer.
    fn call(
        &mut self,
        method: &str,
        params: Value,
        within: Option<Duration>,
        said: &mut Said,
    ) -> Result<Value, String> {
        self.last += 1;
        let (id, started) = (self.last, Instant::now());
        self.say(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))?;
        loop {
            if self.stop.load(Ordering::SeqCst) {
                return Err("it was stopped".into());
            }
            if within.is_some_and(|w| started.elapsed() > w) {
                return Err("it did not answer in time".into());
            }
            let line = match self.lines.recv_timeout(Duration::from_millis(200)) {
                Ok(line) => line,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Err("its program has stopped".into()),
            };
            // Some programs print a line of their own first.
            let Ok(message) = serde_json::from_str::<Value>(&line) else { continue };
            match message["method"].as_str() {
                Some("session/update") => said.hear(&message["params"]["update"]),
                Some("session/request_permission") => {
                    let outcome = self.permission(&message["params"]);
                    let result = json!({ "outcome": outcome });
                    self.say(json!({ "jsonrpc": "2.0", "id": message["id"], "result": result }))?;
                }
                Some(_) if !message["id"].is_null() => {
                    let error = json!({ "code": -32601, "message": "Lillignode does not do that" });
                    self.say(json!({ "jsonrpc": "2.0", "id": message["id"], "error": error }))?;
                }
                Some(_) => {}
                None if message["id"] == id => {
                    return match message.get("error").filter(|e| !e.is_null()) {
                        None => Ok(message["result"].clone()),
                        // The protocol's own number for "sign in first".
                        Some(e) if e["code"] == -32000 => {
                            Err("it asks you to sign in or to set it up. Open it \
                             once in a terminal, then give it the job again"
                                .into())
                        }
                        Some(e) => {
                            let why: String = e["message"]
                                .as_str()
                                .unwrap_or("no reason given")
                                .chars()
                                .take(300)
                                .collect();
                            Err(format!("it answered with an error ({why})"))
                        }
                    };
                }
                None => {}
            }
        }
    }

    /// What the person says to something it wants to do.
    fn permission(&mut self, asked: &Value) -> Value {
        let given = asked["options"].as_array().map_or(&[][..], Vec::as_slice);
        // A card has four options at most: the ways to refuse are kept.
        let refuses = |o: &&Value| o["kind"].as_str().is_some_and(|k| k.starts_with("reject"));
        let mut options: Vec<&Value> = given.iter().filter(|o| !refuses(o)).take(3).collect();
        options.extend(given.iter().filter(refuses).take(4 - options.len()));
        let names: Vec<String> = options
            .iter()
            .map(|o| o["name"].as_str().unwrap_or("Go on").split_whitespace().collect::<Vec<_>>().join(" "))
            .map(|n| n.chars().take(120).collect())
            .collect();
        let call = &asked["toolCall"];
        let mut what = call["title"].as_str().unwrap_or("Something it does not name").to_string();
        if !call["rawInput"].is_null() {
            what.push_str(&format!("\n\n{}", call["rawInput"]));
        }
        let what: String = what
            .chars()
            .filter(|c| (!c.is_control() || *c == '\n') && !crate::handoff::hidden(*c))
            .take(1500)
            .collect();
        match (self.permit)(&what, &names).and_then(|i| options.get(i)) {
            Some(chosen) => json!({ "outcome": "selected", "optionId": chosen["optionId"] }),
            None => json!({ "outcome": "cancelled" }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    /// What a program would send back, in order, whatever it is asked.
    fn hear(lines: &[Value]) -> Receiver<String> {
        let (tx, rx) = mpsc::channel();
        lines.iter().for_each(|l| tx.send(l.to_string()).unwrap());
        rx
    }

    fn chunk(text: &str) -> Value {
        json!({ "method": "session/update", "params": { "update":
            { "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": text } } } })
    }

    fn talk(lines: &[Value], choose: Option<usize>) -> (Result<String, String>, Vec<Value>, Vec<String>) {
        let (rx, stop, mut wrote, mut asked) = (hear(lines), AtomicBool::new(false), Vec::new(), Vec::new());
        let mut permit = |what: &str, options: &[String]| {
            asked.push(format!("{what} | {}", options.join(", ")));
            choose
        };
        let done = Talk { write: &mut wrote, lines: &rx, stop: &stop, permit: &mut permit, last: 0 }
            .prompt("s1", "Find three venues");
        let wrote = String::from_utf8(wrote).unwrap();
        (done, wrote.lines().map(|l| serde_json::from_str(l).unwrap()).collect(), asked)
    }

    #[test]
    fn its_answer_is_what_it_said_after_the_last_thing_it_did() {
        let used =
            json!({ "method": "session/update", "params": { "update": { "sessionUpdate": "tool_call" } } });
        let end = json!({ "id": 1, "result": { "stopReason": "end_turn" } });
        let (done, wrote, _) =
            talk(&[chunk("Let me look."), used, chunk("A, B "), chunk("and C"), end], None);
        assert_eq!(done.unwrap(), "A, B and C");
        assert_eq!(wrote[0]["params"]["prompt"][0]["text"], "Find three venues");
    }

    #[test]
    fn what_it_wants_to_do_waits_for_the_person() {
        let ask = json!({ "id": 7, "method": "session/request_permission", "params": {
            "toolCall": { "title": "Run rm -rf build", "rawInput": { "command": "rm -rf build" } },
            "options": [
                { "optionId": "y", "name": "Allow once", "kind": "allow_once" },
                { "optionId": "n", "name": "Reject", "kind": "reject_once" } ] } });
        let end = json!({ "id": 1, "result": { "stopReason": "end_turn" } });
        let script = [ask, chunk("Done"), end];
        let (_, wrote, asked) = talk(&script, Some(1));
        assert!(asked[0].contains("Run rm -rf build") && asked[0].ends_with("| Allow once, Reject"));
        assert_eq!(wrote[1]["result"]["outcome"], json!({ "outcome": "selected", "optionId": "n" }));
        // The card put away without an answer never lets it go on.
        let (_, wrote, _) = talk(&script, None);
        assert_eq!(wrote[1]["result"]["outcome"]["outcome"], "cancelled");
    }

    #[test]
    fn a_program_that_stops_or_wants_a_sign_in_did_not_do_the_job() {
        let (done, _, _) = talk(&[chunk("half")], None);
        assert_eq!(done.unwrap_err(), "its program has stopped");
        let (done, _, _) = talk(&[json!({ "id": 1, "error": { "code": -32000, "message": "auth" } })], None);
        assert!(done.unwrap_err().contains("sign in"));
        let (done, _, _) = talk(&[json!({ "id": 1, "result": { "stopReason": "refusal" } })], None);
        assert!(done.unwrap_err().contains("refusal"));
    }
}
