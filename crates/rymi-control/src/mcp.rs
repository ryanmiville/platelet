//! `rymi mcp`: the way agents work with rymi. A Model Context Protocol server on stdin and
//! stdout (JSON-RPC, one message a line) whose tools are the note commands the [`table`] marks
//! for agents ([`Agents::Read`], [`Agents::Act`]): reading, searching, creating and editing notes
//! alongside the person. Nothing that drives the window (keys, the switcher, settings, opening
//! a note) is a tool, so an agent never takes the window from the person: it edits any note,
//! the open one included, and its edits merge into what the person is typing.
//!
//! Each tool call is the CLI's own: [`cli::dispatch`] sends it to the running app, or answers it
//! in this process when rymi is closed. Notes are resources too (`rymi://note/<id>`), and a
//! client can subscribe to one to hear when it changes.
//!
//! [`table`]: crate::table

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use rymi_platform::Paths;
use serde_json::{Value, json};

use crate::cli;
use crate::proto::{Command, Reply};
use crate::table::{Agents, COMMANDS};

/// The protocol versions this server speaks, newest first.
const PROTOCOLS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "rymi is the user's Markdown notes app: one note per file, edited with Vim motions in a floating window. \
These tools read and change the notes while the user works in them. Notes are named by their id (from list_notes), their title, or a search that finds only one; leave `note` out for the note open in the user's window. \
read_note returns the note as the user has typed it, even before it is saved, with its version. \
For a small change, edit_note with `old` (text that appears exactly once) and `new`. To rewrite a note, edit_note with `text` and the `base` version you read: only your change is made, and what the user typed meanwhile is kept. \
If an edit is refused because the user changed the same place, read the note again and redo it. Your edits are marked as yours in the user's window, and the user can undo them. \
note_changes shows what the user wrote since your last edit; watch_note waits for the user to change a note.";

/// The text `rymi agent` prints: how to add this server to agents.
pub fn setup() -> String {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "rymi".to_owned());
    let quoted = serde_json::to_string(&exe).unwrap_or_default();
    format!(
        "Agents work with rymi through its MCP server, `rymi mcp`: they read, search, create and edit your notes,\n\
         and their edits merge into what you're typing. They never move your cursor or switch the note you see.\n\n\
         Claude Code:\n  claude mcp add rymi -- {exe} mcp\n\n\
         OpenCode (opencode.json):\n  \"mcp\": {{ \"rymi\": {{ \"type\": \"local\", \"command\": [{quoted}, \"mcp\"] }} }}\n\n\
         Claude Desktop, Cursor and other clients (mcpServers):\n  \"rymi\": {{ \"command\": {quoted}, \"args\": [\"mcp\"] }}\n\n\
         Add `--as <name>` after `mcp` to choose the name rymi shows beside the agent's lines.\n"
    )
}

/// One tool: its name, what the model is told, its arguments' schema, and the table row it is.
struct Tool {
    name: &'static str,
    /// The table rows it runs.
    rows: &'static [&'static str],
    description: &'static str,
    schema: fn() -> Value,
}

fn note_arg() -> Value {
    json!({"type": "string", "description": "The note: its id, title, or a search that finds only it; or the absolute path of a Markdown file anywhere, to work on that file in place. Leave out for the note open in the user's window."})
}

fn schema(props: Value, required: &[&str]) -> Value {
    json!({"type": "object", "properties": props, "required": required})
}

const TOOLS: &[Tool] = &[
    Tool { name: "list_notes", rows: &["list"], description: "Every note, most recently changed first: id and title.", schema: || schema(json!({}), &[]) },
    Tool { name: "search_notes", rows: &["search"], description: "Notes whose title fuzzily matches the query, then notes whose text contains it.", schema: || schema(json!({"query": {"type": "string"}}), &["query"]) },
    Tool { name: "read_note", rows: &["read"], description: "A note's Markdown as the user has typed it, with its id and version (for edit_note's `base`).", schema: || schema(json!({"note": note_arg()}), &[]) },
    Tool {
        name: "create_note",
        rows: &["new"],
        description: "Creates a note. It doesn't open in the user's window. Its first line titles it unless `title` is given.",
        schema: || schema(json!({"text": {"type": "string", "description": "The Markdown."}, "title": {"type": "string"}}), &["text"]),
    },
    Tool {
        name: "edit_note",
        rows: &["write", "edit"],
        description: "Changes a note. Either `old` (text that appears exactly once in it) and `new` (its replacement; empty deletes it), or `text` (the whole new note) with `base` (the version read_note gave): only the change from that version is made, merged with what the user typed since. Refused where the user changed the same place: read again and redo it.",
        schema: || {
            schema(
                json!({
                    "note": note_arg(),
                    "old": {"type": "string", "description": "Text to replace; must appear exactly once."},
                    "new": {"type": "string", "description": "What replaces `old`."},
                    "text": {"type": "string", "description": "The whole new note (with `base`)."},
                    "base": {"type": "string", "description": "The version of the note `text` was made from."}
                }),
                &[],
            )
        },
    },
    Tool { name: "append_to_note", rows: &["append"], description: "Adds Markdown on a new line at the end of a note.", schema: || schema(json!({"note": note_arg(), "text": {"type": "string"}}), &["text"]) },
    Tool { name: "list_tasks", rows: &["tasks"], description: "A note's task items (`- [ ]`), numbered from 1, checked or not.", schema: || schema(json!({"note": note_arg()}), &[]) },
    Tool { name: "check_task", rows: &["task"], description: "Checks a task item, or unchecks it if checked, by its number from list_tasks.", schema: || schema(json!({"note": note_arg(), "number": {"type": "integer", "minimum": 1}}), &["number"]) },
    Tool {
        name: "note_changes",
        rows: &["changes"],
        description: "What the user wrote by hand since an agent's last edit of a note (or of every note an agent edited), as a unified diff.",
        schema: || schema(json!({"note": note_arg()}), &[]),
    },
    Tool {
        name: "watch_note",
        rows: &["watch"],
        description: "Waits until a note changes from `version` (the version it has now, if left out), then returns it. Use it to follow what the user does next.",
        schema: || schema(json!({"note": note_arg(), "version": {"type": "string"}, "timeout_seconds": {"type": "number", "description": "How long to wait (60 by default, at most 300)."}}), &[]),
    },
];

/// Rows the table gives agents without a tool here, or tools on rows it doesn't (run by
/// `--check`).
pub fn check() -> Vec<String> {
    let mut problems = Vec::new();
    for row in COMMANDS.iter().filter(|r| r.agents != Agents::No) {
        if !TOOLS.iter().any(|t| t.rows.contains(&row.name)) {
            problems.push(format!("{}: agents may run it, but no MCP tool does", row.name));
        }
    }
    for t in TOOLS {
        for name in t.rows {
            if !COMMANDS.iter().any(|r| r.name == *name && r.agents != Agents::No) {
                problems.push(format!("{}: its row {name} isn't marked for agents", t.name));
            }
        }
    }
    problems
}

/// Words in a client's name, capitalised: `claude-code` is "Claude Code".
fn display_name(name: &str) -> String {
    name.split(['-', '_', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn arg(args: &Value, key: &str) -> Option<String> {
    args.get(key).and_then(Value::as_str).map(str::to_owned)
}

/// The command a tool call is, or what's wrong with its arguments.
fn command(tool: &str, args: &Value) -> Result<Command, String> {
    let note = arg(args, "note");
    let need = |k: &str| arg(args, k).ok_or_else(|| format!("`{k}` is needed"));
    Ok(match tool {
        "list_notes" => Command::List,
        "search_notes" => Command::Search { query: need("query")? },
        "read_note" => Command::Read { note },
        "create_note" => Command::New { title: arg(args, "title"), text: need("text")?, show: false },
        "edit_note" => match (arg(args, "old"), arg(args, "text")) {
            (Some(old), _) => Command::Edit { note, old, new: arg(args, "new").unwrap_or_default() },
            (None, Some(text)) => Command::Write { note, text, base: Some(arg(args, "base").ok_or("`base` (the version you read) is needed with `text`")?) },
            (None, None) => return Err("give `old` and `new`, or `text` and `base`".into()),
        },
        "append_to_note" => Command::Append { note, text: need("text")? },
        "list_tasks" => Command::Tasks { note },
        "check_task" => Command::Task { note, number: args.get("number").and_then(Value::as_u64).ok_or("`number` is needed")? as usize },
        "note_changes" => Command::Changes { note },
        "watch_note" => Command::Watch { note, version: arg(args, "version") },
        other => return Err(format!("no tool {other}")),
    })
}

/// A reply as the tool's text.
fn text_of(reply: &Reply) -> String {
    match reply {
        Reply::Ok { message } => message.clone(),
        Reply::Notes { notes } if notes.is_empty() => "no notes".to_owned(),
        Reply::Notes { notes } => notes.iter().map(|n| if n.title == n.id { n.id.clone() } else { format!("{} (id: {})", n.title, n.id) }).collect::<Vec<_>>().join("\n"),
        Reply::Note { id, title, text, version } => format!("id: {id}\ntitle: {title}\nversion: {version}\n\n{text}"),
        Reply::Wrote { message, version, .. } => format!("{message}; it is now version {version}"),
        Reply::Unchanged { id, version } => format!("{id} hasn't changed (version {version})"),
        Reply::Tasks { tasks, .. } if tasks.is_empty() => "no tasks".to_owned(),
        Reply::Tasks { tasks, .. } => tasks.iter().enumerate().map(|(i, t)| format!("{}. [{}] {}", i + 1, if t.done { "x" } else { " " }, t.text)).collect::<Vec<_>>().join("\n"),
        Reply::Changes { changes } if changes.is_empty() => "nothing was written by hand since the agents' last edits".to_owned(),
        Reply::Changes { changes } => changes
            .iter()
            .map(|c| if c.diff.is_empty() { format!("{}: nothing written since {}'s last edit (version {})", c.id, c.agent, c.version) } else { format!("{} (now version {}):\n{}", c.id, c.version, c.diff) })
            .collect::<Vec<_>>()
            .join("\n"),
        Reply::Error { message, .. } => message.clone(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

fn note_uri(id: &str) -> String {
    format!("rymi://note/{}", id.replace('%', "%25").replace(' ', "%20"))
}

fn uri_note(uri: &str) -> Option<String> {
    Some(uri.strip_prefix("rymi://note/")?.replace("%20", " ").replace("%25", "%"))
}

/// The server's state between messages.
struct Server {
    paths: Paths,
    /// The agent's name: `--as`, else the client's.
    by: Option<String>,
    out: Arc<Mutex<std::io::Stdout>>,
    /// Subscribed notes, by URI, with the version last seen.
    subscribed: Arc<Mutex<HashMap<String, Option<String>>>>,
}

impl Server {
    fn send(&self, msg: &Value) {
        write_line(&self.out, msg);
    }

    fn call(&self, command: Command, wait: Duration) -> Reply {
        match command {
            Command::Watch { note, version } => cli::watch(note, version, wait, self.by.as_deref(), &self.paths),
            c => cli::dispatch(c, self.by.as_deref(), &self.paths),
        }
    }

    fn handle(&mut self, msg: &Value) -> Option<Value> {
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(Value::as_str).unwrap_or_default();
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        let result = match method {
            "initialize" => {
                if self.by.is_none() {
                    self.by = params.pointer("/clientInfo/name").and_then(Value::as_str).map(display_name).filter(|n| !n.is_empty());
                }
                let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOLS[0]);
                let version = PROTOCOLS.iter().find(|v| **v == asked).copied().unwrap_or(PROTOCOLS[0]);
                Ok(json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {}, "resources": {"subscribe": true}},
                    "serverInfo": {"name": "rymi", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": INSTRUCTIONS,
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": TOOLS.iter().map(|t| json!({"name": t.name, "description": t.description, "inputSchema": (t.schema)()})).collect::<Vec<_>>()})),
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or_default();
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                let wait = Duration::from_secs_f64(args.get("timeout_seconds").and_then(Value::as_f64).unwrap_or(60.0).clamp(0.0, 300.0));
                let (text, error) = match command(name, &args) {
                    Ok(c) => {
                        let reply = self.call(c, wait);
                        (text_of(&reply), reply.is_error())
                    }
                    Err(e) => (e, true),
                };
                Ok(json!({"content": [{"type": "text", "text": text}], "isError": error}))
            }
            "resources/list" => match self.call(Command::List, Duration::ZERO) {
                Reply::Notes { notes } => Ok(json!({"resources": notes.iter().map(|n| json!({"uri": note_uri(&n.id), "name": n.title, "mimeType": "text/markdown"})).collect::<Vec<_>>()})),
                other => Err(text_of(&other)),
            },
            "resources/read" => {
                let uri = params.get("uri").and_then(Value::as_str).unwrap_or_default().to_owned();
                match uri_note(&uri).map(|note| self.call(Command::Read { note: Some(note) }, Duration::ZERO)) {
                    Some(Reply::Note { text, .. }) => Ok(json!({"contents": [{"uri": uri, "mimeType": "text/markdown", "text": text}]})),
                    Some(other) => Err(text_of(&other)),
                    None => Err(format!("not a note: {uri}")),
                }
            }
            "resources/subscribe" | "resources/unsubscribe" => {
                let uri = params.get("uri").and_then(Value::as_str).unwrap_or_default().to_owned();
                let mut subs = self.subscribed.lock().unwrap_or_else(PoisonError::into_inner);
                if method == "resources/subscribe" {
                    subs.insert(uri, None);
                } else {
                    subs.remove(&uri);
                }
                Ok(json!({}))
            }
            _ if id.is_none() => return None,
            other => {
                return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("no method {other}")}}));
            }
        };
        let id = id?;
        Some(match result {
            Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
            Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": e}}),
        })
    }
}

fn write_line(out: &Mutex<std::io::Stdout>, msg: &Value) {
    let mut out = out.lock().unwrap_or_else(PoisonError::into_inner);
    let mut line = serde_json::to_vec(msg).unwrap_or_default();
    line.push(b'\n');
    out.write_all(&line).ok();
    out.flush().ok();
}

/// Tells the client when a subscribed note changes, checking twice a second.
fn follow_subscriptions(paths: Paths, out: Arc<Mutex<std::io::Stdout>>, subscribed: Arc<Mutex<HashMap<String, Option<String>>>>) {
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let subs: Vec<(String, Option<String>)> = subscribed.lock().unwrap_or_else(PoisonError::into_inner).iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        for (uri, seen) in subs {
            let Some(note) = uri_note(&uri) else { continue };
            if let Reply::Note { version, .. } = cli::dispatch(Command::Watch { note: Some(note), version: seen.clone() }, None, &paths) {
                if seen.is_some() {
                    write_line(&out, &json!({"jsonrpc": "2.0", "method": "notifications/resources/updated", "params": {"uri": uri}}));
                }
                if let Some(v) = subscribed.lock().unwrap_or_else(PoisonError::into_inner).get_mut(&uri) {
                    *v = Some(version);
                }
            }
        }
    }
}

/// Runs the server until stdin closes. Returns the exit code.
pub fn serve(paths: &Paths, by: Option<String>) -> i32 {
    let out = Arc::new(Mutex::new(std::io::stdout()));
    let subscribed = Arc::new(Mutex::new(HashMap::new()));
    let mut server = Server { paths: paths.clone(), by, out: out.clone(), subscribed: subscribed.clone() };
    let (p, o, s) = (paths.clone(), out, subscribed);
    std::thread::Builder::new().name("rymi-mcp-subscriptions".into()).spawn(move || follow_subscriptions(p, o, s)).ok();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(Value::Array(batch)) => {
                let replies: Vec<Value> = batch.iter().filter_map(|m| server.handle(m)).collect();
                (!replies.is_empty()).then(|| Value::Array(replies))
            }
            Ok(msg) => server.handle(&msg),
            Err(e) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": e.to_string()}})),
        };
        if let Some(r) = reply {
            server.send(&r);
        }
    }
    0
}
