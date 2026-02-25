#![cfg(feature = "oracle-neovim")]

use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};

use async_compat::Compat;
use async_trait::async_trait;
use nvim_rs::{
    Handler, Neovim, UiAttachOptions, Value, create::tokio::new_child_cmd, error::LoopError,
};
use serde::Deserialize;
use tokio::process::{Child, ChildStdin, Command};
use vim_headless_core::{Engine, InputEvent, Mode};

#[derive(Clone, Debug, Deserialize)]
struct OracleCase {
    name: String,
    initial_state: String,
    initial_mode: CaseMode,
    #[serde(default = "default_expected_match")]
    expected_match: bool,
    steps: Vec<CaseStep>,
}

fn default_expected_match() -> bool {
    true
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum CaseMode {
    Normal,
    Insert,
    VisualChar,
    VisualLine,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum CaseStep {
    Key {
        key: String,
        #[serde(default)]
        shift: bool,
        #[serde(default)]
        control: bool,
        #[serde(default)]
        option: bool,
        #[serde(default)]
        command: bool,
    },
    Text {
        text: String,
    },
}

#[derive(Clone, Debug)]
struct ParsedState {
    text: String,
    cursor: usize,
    selection: Option<(usize, usize)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Snapshot {
    text: String,
    mode: Mode,
    cursor: usize,
    selection: Option<(usize, usize)>,
}

enum CaseOutcome {
    Match,
    ExpectedMismatch,
}

#[derive(Clone)]
struct NvimHandler;

#[async_trait]
impl Handler for NvimHandler {
    type Writer = nvim_rs::compat::tokio::Compat<ChildStdin>;

    async fn handle_request(
        &self,
        _event_name: String,
        _arguments: Vec<Value>,
        _neovim: Neovim<Self::Writer>,
    ) -> Result<Value, Value> {
        Ok(Value::Nil)
    }

    async fn handle_notify(
        &self,
        _event_name: String,
        _arguments: Vec<Value>,
        _neovim: Neovim<Self::Writer>,
    ) {
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let Some(input_path) = std::env::args().nth(1) else {
        eprintln!("usage: vim_oracle <case-file-or-dir>");
        std::process::exit(2);
    };

    let case_paths = match collect_case_paths(Path::new(&input_path)) {
        Ok(paths) => paths,
        Err(error) => {
            eprintln!("failed collecting cases: {error}");
            std::process::exit(1);
        }
    };

    if case_paths.is_empty() {
        eprintln!("no case files found at {}", input_path);
        std::process::exit(1);
    }

    let mut passed = 0usize;
    for case_path in case_paths {
        let case = match read_case(&case_path) {
            Ok(case) => case,
            Err(error) => {
                eprintln!("{}: {error}", case_path.display());
                std::process::exit(1);
            }
        };

        match run_case(case.clone()).await {
            Ok(CaseOutcome::Match) => {
                passed += 1;
                println!("ok     {} ({})", case.name, case_path.display());
            }
            Ok(CaseOutcome::ExpectedMismatch) => {
                passed += 1;
                println!("xfail  {} ({})", case.name, case_path.display());
            }
            Err(error) => {
                eprintln!("FAIL {} ({})", case.name, case_path.display());
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
    }

    println!("pass {passed}");
}

async fn run_case(case: OracleCase) -> Result<CaseOutcome, String> {
    let initial = parse_marked_state(&case.initial_state)?;

    let mut engine = Engine::default();
    let _ = engine.apply(InputEvent::SetText {
        text: initial.text.clone(),
        cursor: initial.cursor,
    });
    apply_initial_mode_to_engine(&mut engine, &case.initial_mode, &initial)?;

    let mut nvim = NvimSession::new().await?;
    nvim.set_state(&initial).await?;
    nvim.set_mode(&case.initial_mode, &initial).await?;

    for step in &case.steps {
        match step {
            CaseStep::Key {
                key,
                shift,
                control,
                option,
                command,
            } => {
                let _ = engine.apply(InputEvent::KeyPress {
                    key: key.clone(),
                    shift: *shift,
                    control: *control,
                    option: *option,
                    command: *command,
                });

                let nvim_key = to_nvim_key(key, *shift, *control, *option, *command)?;
                nvim.input(&nvim_key).await?;
            }
            CaseStep::Text { text } => {
                let _ = engine.apply(InputEvent::TextInsert { text: text.clone() });
                nvim.input(text).await?;
            }
        }
    }

    let engine_snapshot = Snapshot {
        text: engine.text().to_string(),
        mode: engine.mode(),
        cursor: engine.cursor(),
        selection: engine.visual_range(),
    };
    let nvim_snapshot = nvim.snapshot().await?;

    if case.expected_match {
        if engine_snapshot == nvim_snapshot {
            return Ok(CaseOutcome::Match);
        }

        return Err(format!(
            "engine != nvim\nengine: {:?}\nnvim:   {:?}",
            engine_snapshot, nvim_snapshot
        ));
    }

    if engine_snapshot != nvim_snapshot {
        return Ok(CaseOutcome::ExpectedMismatch);
    }

    Err("case expected mismatch but matched nvim".to_string())
}

fn apply_initial_mode_to_engine(
    engine: &mut Engine,
    mode: &CaseMode,
    initial: &ParsedState,
) -> Result<(), String> {
    match mode {
        CaseMode::Insert => engine.set_mode(Mode::Insert),
        CaseMode::Normal => engine.set_mode(Mode::Normal),
        CaseMode::VisualChar => {
            let Some((start, end)) = initial.selection else {
                return Err("visual_char requires selection markers «...»".to_string());
            };
            engine.set_visual_selection(start, end, false);
        }
        CaseMode::VisualLine => {
            let Some((start, end)) = initial.selection else {
                return Err("visual_line requires selection markers «...»".to_string());
            };
            engine.set_visual_selection(start, end, true);
        }
    }
    Ok(())
}

fn collect_case_paths(path: &Path) -> Result<Vec<PathBuf>, String> {
    if path.is_file() {
        return Ok(vec![path.to_path_buf()]);
    }

    if !path.is_dir() {
        return Err(format!("{} is not a file or directory", path.display()));
    }

    let mut paths = Vec::new();
    let entries = fs::read_dir(path).map_err(|error| error.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let entry_path = entry.path();
        if entry_path.extension() == Some(OsStr::new("json")) {
            paths.push(entry_path);
        }
    }
    paths.sort();
    Ok(paths)
}

fn read_case(path: &Path) -> Result<OracleCase, String> {
    let raw = fs::read_to_string(path).map_err(|error| error.to_string())?;
    serde_json::from_str(&raw).map_err(|error| error.to_string())
}

fn parse_marked_state(marked: &str) -> Result<ParsedState, String> {
    let mut text = String::with_capacity(marked.len());
    let mut cursor = None;
    let mut selection_start = None;
    let mut selection_end = None;

    for character in marked.chars() {
        match character {
            'ˇ' => {
                if cursor.is_some() {
                    return Err("state contains multiple cursor markers".to_string());
                }
                cursor = Some(text.len());
            }
            '«' => {
                if selection_start.is_some() {
                    return Err("state contains multiple selection starts".to_string());
                }
                selection_start = Some(text.len());
            }
            '»' => {
                if selection_end.is_some() {
                    return Err("state contains multiple selection ends".to_string());
                }
                selection_end = Some(text.len());
            }
            _ => text.push(character),
        }
    }

    let cursor = cursor.ok_or_else(|| "state is missing cursor marker ˇ".to_string())?;
    let selection = match (selection_start, selection_end) {
        (Some(start), Some(end)) => Some((start.min(end), start.max(end))),
        (None, None) => None,
        _ => return Err("selection markers must include both « and »".to_string()),
    };

    Ok(ParsedState {
        text,
        cursor,
        selection,
    })
}

fn to_nvim_key(
    key: &str,
    shift: bool,
    control: bool,
    option: bool,
    command: bool,
) -> Result<String, String> {
    let normalized = match key {
        "escape" => "Esc",
        "enter" => "CR",
        "tab" => "Tab",
        "space" => "Space",
        "backspace" => "BS",
        "left" => "Left",
        "right" => "Right",
        "up" => "Up",
        "down" => "Down",
        "<" => "lt",
        other => other,
    };

    let special = shift || control || option || command || normalized.chars().count() != 1;
    if !special {
        return Ok(normalized.to_string());
    }

    let mut output = String::from("<");
    if shift {
        output.push_str("S-");
    }
    if control {
        output.push_str("C-");
    }
    if option {
        output.push_str("M-");
    }
    if command {
        output.push_str("D-");
    }

    if normalized.is_empty() {
        return Err("empty key".to_string());
    }

    output.push_str(normalized);
    output.push('>');
    Ok(output)
}

struct NvimSession {
    nvim: Neovim<nvim_rs::compat::tokio::Compat<ChildStdin>>,
    _join_handle: tokio::task::JoinHandle<Result<(), Box<LoopError>>>,
    _child: Child,
}

impl NvimSession {
    async fn new() -> Result<Self, String> {
        let (nvim, join_handle, child) = Compat::new(async {
            let (nvim, join_handle, child) = new_child_cmd(
                Command::new("nvim")
                    .arg("--embed")
                    .arg("--clean")
                    .arg("-n")
                    .arg("-m"),
                NvimHandler,
            )
            .await
            .map_err(|error| error.to_string())?;

            nvim.ui_attach(120, 80, &UiAttachOptions::default())
                .await
                .map_err(|error| error.to_string())?;

            Ok::<_, String>((nvim, join_handle, child))
        })
        .await
        .map_err(|error| error.to_string())?;

        Ok(Self {
            nvim,
            _join_handle: join_handle,
            _child: child,
        })
    }

    async fn set_state(&mut self, state: &ParsedState) -> Result<(), String> {
        let lines = state
            .text
            .split('\n')
            .map(|line| line.to_string())
            .collect::<Vec<_>>();

        let buffer = self
            .nvim
            .get_current_buf()
            .await
            .map_err(|error| error.to_string())?;
        buffer
            .set_lines(0, -1, false, lines)
            .await
            .map_err(|error| error.to_string())?;

        self.nvim
            .input("<Esc>")
            .await
            .map_err(|error| error.to_string())?;
        self.nvim
            .input("<Esc>")
            .await
            .map_err(|error| error.to_string())?;

        let (row, col) = offset_to_row_col(&state.text, state.cursor);
        self.set_cursor(row, col).await
    }

    async fn set_mode(&mut self, mode: &CaseMode, state: &ParsedState) -> Result<(), String> {
        match mode {
            CaseMode::Normal => Ok(()),
            CaseMode::Insert => self.input("i").await,
            CaseMode::VisualChar => {
                let Some((start, end)) = state.selection else {
                    return Err("visual_char requires selection markers «...»".to_string());
                };
                self.set_visual_selection(&state.text, start, end, false).await
            }
            CaseMode::VisualLine => {
                let Some((start, end)) = state.selection else {
                    return Err("visual_line requires selection markers «...»".to_string());
                };
                self.set_visual_selection(&state.text, start, end, true).await
            }
        }
    }

    async fn set_visual_selection(
        &mut self,
        text: &str,
        start: usize,
        end: usize,
        linewise: bool,
    ) -> Result<(), String> {
        let (start_row, start_col) = offset_to_row_col(text, start);
        self.set_cursor(start_row, start_col).await?;

        if linewise {
            self.input("V").await?;
        } else {
            self.input("v").await?;
        }

        let target = if linewise {
            end
        } else if start == end {
            end
        } else {
            previous_char_offset(text, end).unwrap_or(start)
        };
        let (end_row, end_col) = offset_to_row_col(text, target);
        self.set_cursor(end_row, end_col).await
    }

    async fn set_cursor(&mut self, row: u32, col: u32) -> Result<(), String> {
        let window = self
            .nvim
            .get_current_win()
            .await
            .map_err(|error| error.to_string())?;
        window
            .set_cursor((row as i64 + 1, col as i64))
            .await
            .map_err(|error| error.to_string())
    }

    async fn input(&mut self, text: &str) -> Result<(), String> {
        self.nvim
            .input(text)
            .await
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    async fn snapshot(&mut self) -> Result<Snapshot, String> {
        let buffer = self
            .nvim
            .get_current_buf()
            .await
            .map_err(|error| error.to_string())?;
        let text: String = buffer
            .get_lines(0, -1, false)
            .await
            .map_err(|error| error.to_string())?
            .join("\n");

        let mode_name = self
            .nvim
            .get_mode()
            .await
            .map_err(|error| error.to_string())?
            .into_iter()
            .find_map(|(key, value)| {
                if key.as_str() == Some("mode") {
                    value.as_str().map(ToString::to_string)
                } else {
                    None
                }
            })
            .ok_or_else(|| "missing nvim mode".to_string())?;

        let mode = match mode_name.as_str() {
            "n" => Mode::Normal,
            "i" => Mode::Insert,
            "v" => Mode::VisualChar,
            "V" => Mode::VisualLine,
            "R" => Mode::Insert,
            other => return Err(format!("unsupported nvim mode {other}")),
        };

        let cursor_row = self.read_u32("echo line('.')").await?.saturating_sub(1);
        let cursor_col = self.read_u32("echo col('.')").await?.saturating_sub(1);
        let selection_row = self.read_u32("echo line('v')").await?.saturating_sub(1);
        let selection_col = self.read_u32("echo col('v')").await?.saturating_sub(1);

        let cursor = row_col_to_offset(&text, cursor_row, cursor_col);
        let selection = if mode == Mode::VisualChar {
            let anchor = row_col_to_offset(&text, selection_row, selection_col);
            let start = anchor.min(cursor);
            let inclusive_end = anchor.max(cursor);
            let end = next_char_offset(&text, inclusive_end).unwrap_or(text.len());
            Some((start, end))
        } else if mode == Mode::VisualLine {
            let top_row = selection_row.min(cursor_row);
            let bottom_row = selection_row.max(cursor_row);
            let start = row_col_to_offset(&text, top_row, 0);
            let end = if bottom_row + 1 < line_count(&text) {
                row_col_to_offset(&text, bottom_row + 1, 0)
            } else {
                text.len()
            };
            Some((start, end))
        } else {
            None
        };

        Ok(Snapshot {
            text,
            mode,
            cursor,
            selection,
        })
    }

    async fn read_u32(&mut self, command: &str) -> Result<u32, String> {
        self.nvim
            .command_output(command)
            .await
            .map_err(|error| error.to_string())?
            .trim()
            .parse::<u32>()
            .map_err(|error| error.to_string())
    }
}

fn offset_to_row_col(text: &str, offset: usize) -> (u32, u32) {
    let clamped = offset.min(text.len());
    let mut row = 0u32;
    let mut line_start = 0usize;

    for (index, character) in text.char_indices() {
        if index >= clamped {
            break;
        }
        if character == '\n' {
            row += 1;
            line_start = index + 1;
        }
    }

    let col = clamped.saturating_sub(line_start) as u32;
    (row, col)
}

fn row_col_to_offset(text: &str, row: u32, col: u32) -> usize {
    let mut current_row = 0u32;
    let mut line_start = 0usize;

    for (index, character) in text.char_indices() {
        if current_row == row {
            break;
        }
        if character == '\n' {
            current_row += 1;
            line_start = index + 1;
        }
    }

    if current_row < row {
        return text.len();
    }

    let line_end = text[line_start..]
        .find('\n')
        .map(|offset| line_start + offset)
        .unwrap_or(text.len());

    line_start.saturating_add(col as usize).min(line_end)
}

fn line_count(text: &str) -> u32 {
    if text.is_empty() {
        return 1;
    }
    (text.bytes().filter(|byte| *byte == b'\n').count() as u32) + 1
}

fn previous_char_offset(text: &str, from_offset: usize) -> Option<usize> {
    if from_offset == 0 {
        return None;
    }
    text.char_indices()
        .take_while(|(offset, _)| *offset < from_offset)
        .map(|(offset, _)| offset)
        .last()
}

fn next_char_offset(text: &str, from_offset: usize) -> Option<usize> {
    if from_offset >= text.len() {
        return None;
    }
    text.char_indices()
        .map(|(offset, _)| offset)
        .find(|offset| *offset > from_offset)
        .or(Some(text.len()))
}
