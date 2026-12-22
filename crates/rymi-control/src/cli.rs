//! `rymi <command>`: parses the words into a [`Command`], sends it to the running app, and when
//! the app is closed answers a command about the notes itself ([`crate::exec`]), so an agent can
//! do everything from a shell. `--json` prints the reply as the protocol writes it.

use std::io::{IsTerminal, Read};

use rymi_notes::{Appearance, Prefs, Setting, Store, TextSize};
use rymi_platform::Paths;

use crate::proto::{Command, ErrorCode, Reply, SettingsTab};
use crate::table::COMMANDS;
use crate::transport;

/// A parsed command line.
#[derive(Debug, PartialEq)]
pub struct Parsed {
    pub command: Command,
    pub json: bool,
    /// `--as <name>`: the agent sending it.
    pub by: Option<String>,
    /// `rymi watch --timeout`: how long to wait.
    pub wait: std::time::Duration,
}

/// How long `rymi watch` waits by default.
pub const WATCH_DEFAULT: std::time::Duration = std::time::Duration::from_secs(60);

/// Whether `args` ask for the CLI rather than the app: any first word that isn't a flag, or
/// `--help` / `--version`. The app's own flags (Rune's `--snap`, `--script`) start the app.
pub fn is_command(args: &[String]) -> bool {
    match args.first().map(String::as_str) {
        None => false,
        Some("--help" | "-h" | "--version" | "--json" | "--as") => true,
        Some(a) => !a.starts_with('-'),
    }
}

/// Words as a shell splits an example (double quotes group words).
pub fn split_example(example: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut any = false;
    for c in example.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            ' ' if !quoted => {
                if any {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(cur);
    }
    // Drop the program's own name.
    if out.first().is_some_and(|w| w == "rymi") {
        out.remove(0);
    }
    out
}

/// Text from the words, or stdin for `-` (and for none, when stdin isn't a terminal).
fn text_or_stdin(words: &[String], allow_empty: bool) -> Result<String, String> {
    let joined = words.join(" ");
    if joined == "-" || (words.is_empty() && !std::io::stdin().is_terminal() && !allow_empty) {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s).map_err(|e| format!("can't read stdin: {e}"))?;
        return Ok(s);
    }
    if words.is_empty() && !allow_empty {
        return Err("give the text, or `-` to read it from stdin".into());
    }
    Ok(unescape(&joined))
}

/// `\n` and `\t` as typed in a shell argument.
fn unescape(s: &str) -> String {
    s.replace("\\n", "\n").replace("\\t", "\t")
}

/// Takes `--flag value` out of `words`.
fn take_flag(words: &mut Vec<String>, flag: &str) -> Result<Option<String>, String> {
    let Some(i) = words.iter().position(|w| w == flag) else { return Ok(None) };
    if i + 1 >= words.len() {
        return Err(format!("{flag} needs a value"));
    }
    let v = words.remove(i + 1);
    words.remove(i);
    Ok(Some(v))
}

/// Takes `--flag` out of `words`: whether it was there.
fn take_switch(words: &mut Vec<String>, flag: &str) -> bool {
    let Some(i) = words.iter().position(|w| w == flag) else { return false };
    words.remove(i);
    true
}

fn rest(words: &[String]) -> Option<String> {
    (!words.is_empty()).then(|| words.join(" "))
}

/// Parses the words after `rymi`. `Ok(None)` is help or version (printed by [`run`]).
pub fn parse(args: &[String]) -> Result<Option<Parsed>, String> {
    let mut words: Vec<String> = args.to_vec();
    let json = if let Some(i) = words.iter().position(|w| w == "--json") {
        words.remove(i);
        true
    } else {
        false
    };
    let by = take_flag(&mut words, "--as")?;
    let mut wait = WATCH_DEFAULT;
    if words.is_empty() {
        return Err("no command: `rymi help` lists them".into());
    }
    let verb = words.remove(0);
    let command = match verb.as_str() {
        "help" | "--help" | "-h" | "--version" => return Ok(None),
        "status" => Command::Status,
        "show" => Command::Show,
        "hide" => Command::Hide,
        "toggle" => Command::Toggle,
        "quit" => Command::Quit,
        "list" | "ls" => Command::List,
        "search" => Command::Search { query: rest(&words).ok_or("search for what?")? },
        "read" | "cat" => Command::Read { note: rest(&words) },
        "new" => {
            let title = take_flag(&mut words, "--title")?;
            let show = !take_switch(&mut words, "--hidden");
            Command::New { title, text: text_or_stdin(&words, true)?, show }
        }
        "write" => {
            let note = take_flag(&mut words, "--note")?;
            let base = take_flag(&mut words, "--base")?;
            Command::Write { note, text: text_or_stdin(&words, false)?, base }
        }
        "edit" => {
            let note = take_flag(&mut words, "--note")?;
            let old = take_flag(&mut words, "--replace")?.ok_or("replace what? `--replace <old> --with <new>`")?;
            let new = take_flag(&mut words, "--with")?.ok_or("replace it with what? `--with <new>` (\"\" deletes it)")?;
            if !words.is_empty() {
                return Err(format!("“{}” isn't part of `rymi edit`: quote the text", words.join(" ")));
            }
            Command::Edit { note, old: unescape(&old), new: unescape(&new) }
        }
        "changes" => Command::Changes { note: rest(&words) },
        "watch" => {
            let note = take_flag(&mut words, "--note")?;
            let version = take_flag(&mut words, "--since")?;
            if let Some(t) = take_flag(&mut words, "--timeout")? {
                wait = std::time::Duration::from_secs_f64(t.trim().parse::<f64>().map_err(|_| format!("“{t}” isn't a number of seconds"))?.max(0.0));
            }
            Command::Watch { note: note.or_else(|| rest(&words)), version }
        }
        "agent" | "agents" => Command::Agent,
        "mcp" => Command::Mcp,
        "append" => {
            let note = take_flag(&mut words, "--note")?;
            Command::Append { note, text: text_or_stdin(&words, false)? }
        }
        "attach" => {
            let note = take_flag(&mut words, "--note")?;
            let file = rest(&words).ok_or("attach which image file?")?;
            Command::Attach { note, path: rymi_platform::expand_path(&file).display().to_string() }
        }
        "open" => Command::Open { note: rest(&words).ok_or("open which note?")? },
        "rename" => {
            let note = take_flag(&mut words, "--note")?;
            Command::Rename { note, title: rest(&words).ok_or("rename it to what?")? }
        }
        "delete" | "rm" => Command::Delete { note: rest(&words) },
        "tasks" => Command::Tasks { note: rest(&words) },
        "task" => {
            let note = take_flag(&mut words, "--note")?;
            let n = rest(&words).ok_or("which task? give its number (`rymi tasks` lists them)")?;
            Command::Task { note, number: n.trim().parse().map_err(|_| format!("“{n}” isn't a task number"))? }
        }
        "keys" => Command::Keys { keys: rest(&words).ok_or("which keys?")? },
        "keymap" => Command::Keymap,
        "browse" if words.iter().any(|w| w == "--close") => Command::CloseBrowser,
        "browse" => Command::Browse { query: rest(&words) },
        "palette" if words.iter().any(|w| w == "--close") => Command::ClosePalette,
        "palette" => Command::Palette { query: rest(&words) },
        "theme" => {
            let w = rest(&words).ok_or("system, light or dark?")?;
            Command::Theme { appearance: Appearance::parse(w.trim()).ok_or_else(|| format!("“{w}” isn't system, light or dark"))? }
        }
        "settings" | "preferences" => Command::Settings {
            tab: match rest(&words) {
                None => None,
                Some(w) => Some(SettingsTab::parse(w.trim()).ok_or_else(|| format!("“{w}” isn't a settings page: general or appearance"))?),
            },
        },
        "config" => Command::Config,
        "set" => Command::Set { setting: setting(&words)? },
        // `rymi ~/code/app/README.md`: open a Markdown file where it is.
        file if rymi_notes::store::looks_like_file(file) && words.is_empty() => Command::Open { note: file.to_owned() },
        other => return Err(format!("unknown command “{other}”: `rymi help` lists them")),
    };
    let mut command = command;
    absolute_files(&mut command);
    Ok(Some(Parsed { command, json, by, wait }))
}

/// A note typed as a path to a Markdown file (`~/x.md`, `./plan.md`) becomes its absolute path,
/// which is how the app and `exec` name a file outside the notes folder.
fn absolute_files(command: &mut Command) {
    let note = match command {
        Command::Open { note } => Some(note),
        Command::Read { note }
        | Command::Write { note, .. }
        | Command::Edit { note, .. }
        | Command::Changes { note }
        | Command::Watch { note, .. }
        | Command::Append { note, .. }
        | Command::Attach { note, .. }
        | Command::Rename { note, .. }
        | Command::Delete { note }
        | Command::Tasks { note }
        | Command::Task { note, .. } => note.as_mut(),
        _ => None,
    };
    if let Some(note) = note
        && rymi_notes::store::looks_like_file(note)
    {
        let path = rymi_platform::expand_path(note.trim());
        // One file, one id: `./a.md`, `../x/a.md` and a symlinked folder all name the same.
        let real = path.canonicalize().ok().or_else(|| Some(path.parent()?.canonicalize().ok()?.join(path.file_name()?)));
        *note = real.unwrap_or(path).display().to_string();
    }
}

/// `rymi set <setting> <value…>`'s words as a [`Setting`].
fn setting(words: &[String]) -> Result<Setting, String> {
    let keys = rymi_notes::prefs::SETTING_KEYS.join(", ");
    let (key, value) = words.split_first().ok_or_else(|| format!("set which setting? {keys}"))?;
    let value = rest(value).ok_or_else(|| format!("set {key} to what?"))?;
    let value = value.trim();
    Ok(match key.as_str() {
        "hotkey" => Setting::Hotkey(value.to_owned()),
        "delete-hotkey" => Setting::DeleteHotkey(value.to_owned()),
        "theme" | "appearance" => Setting::Theme(Appearance::parse(value).ok_or_else(|| format!("“{value}” isn't system, light or dark"))?),
        "text-size" => Setting::TextSize(TextSize::parse(value).ok_or_else(|| format!("“{value}” isn't small, default, large or x-large"))?),
        "counts" => Setting::Counts(match value {
            "on" => true,
            "off" => false,
            _ => return Err(format!("“{value}” isn't on or off")),
        }),
        "notes-folder" if value == "default" => Setting::NotesFolder(None),
        "notes-folder" => Setting::NotesFolder(Some(rymi_platform::expand_path(value))),
        other => return Err(format!("“{other}” isn't a setting: {keys}")),
    })
}

/// The help text.
pub fn help(version: &str) -> String {
    let mut out = format!("rymi {version}: quick Markdown notes with Vim motions.\n\nUsage: rymi [--json] [--as <agent>] <command>   (no command starts the app)\n\n");
    let width = COMMANDS.iter().map(|r| r.usage.chars().count()).max().unwrap_or(0);
    for r in COMMANDS {
        out.push_str(&format!("  {:width$}  {}\n", r.usage, r.summary));
    }
    out.push_str("\nA note is named by its id (file name), its title, or a search that finds only it; a path to a\nMarkdown file (`~/code/app/README.md`) names that file, edited where it is. `rymi <file.md>` opens it.\nEnvironment: RYMI_HOME (all state), RYMI_NOTES_DIR (the notes folder).\n");
    out
}

/// `docs/cli.md`, from the table.
pub fn docs() -> String {
    let mut out = String::from("# The `rymi` command line\n\nGenerated from `crates/rymi-control/src/table.rs` by `cargo run -p rymi-control -- --write`. Don't edit by hand.\n\nEvery action in the app is also a command, so anything a person can do an agent can do from a shell. Commands about the window need the app running; commands about the notes run without it, on the same `rymi-notes` functions (`crates/rymi-control/src/exec.rs`). `--json` prints the reply as the protocol writes it.\n\nAgents work with rymi through its MCP server (`rymi mcp`, set up with `rymi agent`): the commands marked for agents are its tools, and nothing that drives the window is. `--as <name>` sends a command as an agent, so its edits are marked as that agent's.\n\n| Command | Does | Example | Needs the app | Agents (MCP) |\n| --- | --- | --- | --- | --- |\n");
    for r in COMMANDS {
        let needs = crate::cli::parse(&split_example(r.example)).ok().flatten().is_some_and(|p| p.command.needs_app());
        let agents = match r.agents {
            crate::table::Agents::Read => "reads",
            crate::table::Agents::Act => "edits",
            crate::table::Agents::No => "",
        };
        out.push_str(&format!("| `{}` | {} | `{}` | {} | {agents} |\n", r.usage.replace('|', "\\|"), r.summary.replace('|', "\\|"), r.example.replace('|', "\\|"), if needs { "yes" } else { "no" }));
    }
    out
}

/// Runs the command line. Returns the exit code.
pub fn run(args: &[String], version: &str, paths: &Paths) -> i32 {
    let parsed = match parse(args) {
        Ok(Some(p)) => p,
        Ok(None) => {
            if args.first().is_some_and(|a| a == "--version") {
                println!("rymi {version}");
            } else {
                print!("{}", help(version));
            }
            return 0;
        }
        Err(e) => {
            eprintln!("rymi: {e}");
            return 2;
        }
    };
    let reply = match parsed.command {
        Command::Mcp => return crate::mcp::serve(paths, parsed.by),
        Command::Watch { note, version } => watch(note, version, parsed.wait, parsed.by.as_deref(), paths),
        command => dispatch(command, parsed.by.as_deref(), paths),
    };
    print_reply(&reply, parsed.json)
}

/// `rymi watch`: asks until note `note` isn't version `since` (the version it has now, for
/// `None`) any more, or `wait` runs out.
pub fn watch(note: Option<String>, since: Option<String>, wait: std::time::Duration, by: Option<&str>, paths: &Paths) -> Reply {
    let deadline = std::time::Instant::now() + wait;
    let mut since = since;
    loop {
        match dispatch(Command::Watch { note: note.clone(), version: since.clone() }, by, paths) {
            Reply::Note { version, .. } if since.is_none() => since = Some(version),
            Reply::Unchanged { id, version } => {
                if std::time::Instant::now() >= deadline {
                    return Reply::error(ErrorCode::Timeout, format!("{id} is still version {version}"));
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            other => return other,
        }
    }
}

/// Sends `command` to the app, or answers it here when the app is closed and it can be.
pub fn dispatch(command: Command, by: Option<&str>, paths: &Paths) -> Reply {
    let socket = transport::socket_path(&paths.data);
    if let Command::Open { note } = &command
        && rymi_notes::store::is_file_id(note)
        && let Err(e) = touch(note)
    {
        return e;
    }
    let reply = transport::send_as(&socket, command.clone(), by.map(str::to_owned));
    match reply {
        Reply::Error { code: ErrorCode::NotRunning, .. } => {}
        other => return other,
    }
    match command {
        Command::Show | Command::Toggle => return start_app(&socket, Command::Show),
        Command::Open { .. } => return start_app(&socket, command),
        ref c if c.needs_app() => return Reply::error(ErrorCode::NotRunning, "rymi isn't running: `rymi show` starts it"),
        _ => {}
    }
    local(&command, by, paths)
}

/// Answers a notes command in this process, keeping the shared prefs.
fn local(command: &Command, by: Option<&str>, paths: &Paths) -> Reply {
    let mut prefs = Prefs::load(&paths.data);
    let paths = paths.clone().with_notes_folder(prefs.notes_folder.as_deref());
    let store = Store::open(&paths.notes);
    let journal = rymi_notes::journal::Journal::open(&paths.data);
    let before = prefs.clone();
    let mut cx = crate::exec::Ctx { store: &store, journal: &journal, live: &mut crate::exec::Closed, by };
    let reply = crate::exec::answer(&mut cx, &mut prefs, command).unwrap_or_else(|| Reply::error(ErrorCode::NotRunning, "rymi isn't running"));
    if prefs != before
        && let Err(e) = prefs.save(&paths.data)
    {
        eprintln!("rymi: {e}");
    }
    reply
}

/// A Markdown file named to open that doesn't exist yet is made, empty, as an editor would make
/// it on saving (its folder must exist).
fn touch(path: &str) -> Result<(), Reply> {
    let p = std::path::Path::new(path);
    if p.exists() {
        return Ok(());
    }
    match p.parent() {
        Some(dir) if dir.is_dir() => std::fs::write(p, "").map_err(|e| Reply::error(ErrorCode::Failed, format!("can't create {path}: {e}"))),
        _ => Err(Reply::error(ErrorCode::NotFound, format!("{path}: no such folder"))),
    }
}

/// Starts the app in the background, then sends it `then` (showing its window) once it listens:
/// on macOS it starts hidden, waiting for the hotkey.
fn start_app(socket: &std::path::Path, then: Command) -> Reply {
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => return Reply::error(ErrorCode::Failed, format!("can't find rymi's binary: {e}")),
    };
    match std::process::Command::new(exe).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() {
        Ok(_) => {}
        Err(e) => return Reply::error(ErrorCode::Failed, format!("can't start rymi: {e}")),
    }
    let deadline = std::time::Instant::now() + transport::REPLY_TIMEOUT;
    loop {
        match transport::send(socket, then.clone()) {
            Reply::Error { code: ErrorCode::NotRunning, .. } if std::time::Instant::now() < deadline => std::thread::sleep(std::time::Duration::from_millis(20)),
            Reply::Error { code: ErrorCode::NotRunning, .. } => return Reply::error(ErrorCode::Timeout, "started rymi, but it isn't answering"),
            reply if reply.is_error() => return reply,
            Reply::Ok { message } if matches!(then, Command::Open { .. }) => return Reply::ok(format!("started rymi, {message}")),
            _ => return Reply::ok("started rymi"),
        }
    }
}

fn print_reply(reply: &Reply, json: bool) -> i32 {
    if json {
        println!("{}", serde_json::to_string_pretty(reply).unwrap_or_default());
        return i32::from(reply.is_error());
    }
    match reply {
        Reply::Ok { message } => println!("{message}"),
        Reply::Status(s) => {
            println!("rymi {}", s.version);
            println!("window:     {}", if s.visible { "showing" } else { "hidden" });
            match &s.note {
                Some(n) => println!("note:       {} [{}]", n.title, n.id),
                None => println!("note:       none"),
            }
            if let Some(m) = &s.vim_mode {
                println!("vim:        {m}{}", if s.pending.is_empty() { String::new() } else { format!(" (pending {})", s.pending) });
            }
            if let Some(q) = &s.browsing {
                println!("switcher:   open, “{q}”");
            }
            if let Some(q) = &s.palette {
                println!("palette:    open, “{q}”");
            }
            if let Some(n) = &s.deleting {
                println!("asking:     delete “{n}”?");
            }
            println!("theme:      {} ({})", s.appearance.word(), if s.dark { "dark" } else { "light" });
            println!("notes:      {} in {}", s.notes, s.folder);
            println!("words:      {}", s.words);
        }
        Reply::Notes { notes } => {
            for n in notes {
                if n.title == n.id {
                    println!("{}", n.id);
                } else {
                    println!("{}  [{}]", n.title, n.id);
                }
            }
        }
        Reply::Note { text, .. } => print!("{text}{}", if text.ends_with('\n') || text.is_empty() { "" } else { "\n" }),
        Reply::Wrote { message, version, .. } => println!("{message} (version {version})"),
        Reply::Unchanged { id, version } => println!("{id} hasn't changed (version {version})"),
        Reply::Changes { changes } => {
            if changes.is_empty() {
                println!("nothing written since the agents' last edits");
            }
            for c in changes {
                if c.diff.is_empty() {
                    println!("{}: nothing written since {}'s last edit", c.id, c.agent);
                } else {
                    print!("{}", c.diff);
                }
            }
        }
        Reply::Tasks { tasks, .. } => {
            for (i, t) in tasks.iter().enumerate() {
                println!("{}. [{}] {}", i + 1, if t.done { "x" } else { " " }, t.text);
            }
        }
        Reply::Config(c) => {
            match &c.hotkey_refused {
                Some(why) => println!("hotkey:        {} (not working: {why})", c.hotkey),
                None => println!("hotkey:        {}", c.hotkey),
            }
            println!("delete-hotkey: {}", c.delete_hotkey);
            println!("theme:         {}", c.theme.word());
            println!("text-size:     {}", c.text_size.word());
            println!("counts:        {}", if c.counts { "on" } else { "off" });
            println!("notes-folder:  {}{}", c.notes_folder, if c.notes_folder_default { " (default)" } else { "" });
        }
        Reply::Keymap(k) => {
            println!("{}{}", k.file, if k.exists { "" } else { " (not there yet: put `[keys]` in it, then lines like `gl = \"$\"`)" });
            let width = k.mappings.iter().map(|m| m.keys.chars().count()).max().unwrap_or(0);
            for m in &k.mappings {
                println!("  {:width$}  {}  ({})", m.keys, m.does, m.modes);
            }
            for p in &k.problems {
                eprintln!("rymi: skipped {p}");
            }
        }
        Reply::Error { message, .. } => {
            eprintln!("rymi: {message}");
            return 1;
        }
    }
    0
}

/// Problems with the CLI spelling (run by `--check`).
pub fn check() -> Vec<String> {
    let mut problems = crate::table::check();
    problems.extend(crate::mcp::check());
    problems
}
