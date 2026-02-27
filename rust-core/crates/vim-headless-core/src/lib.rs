mod char_classifier;
mod insert_ops;
mod key_dispatch;
mod motion;
mod normal_ops;
mod registers;
mod repeat;
mod text_objects;
mod text_primitives;
mod visual;
mod word_targets;

use crate::registers::Registers;
use crate::repeat::{InsertRecording, InsertRepeatOrigin, RepeatableChange};
use crate::text_primitives::{last_character_offset_in_line, line_end_offset, line_start_offset};

use serde::{Deserialize, Serialize};
#[cfg(feature = "ffi")]
use std::ffi::{CStr, CString};
#[cfg(feature = "ffi")]
use std::os::raw::c_char;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Normal,
    Insert,
    VisualChar,
    VisualLine,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InputEvent {
    SetText {
        text: String,
        cursor: usize,
    },
    TextInsert {
        text: String,
    },
    KeyPress {
        key: String,
        shift: bool,
        control: bool,
        option: bool,
        command: bool,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EditOperation {
    Insert { index: usize, text: String },
    Delete { start: usize, end: usize },
    SetCursor { index: usize },
    SetSelection { start: usize, end: usize },
    SetMode { mode: Mode },
    ReplaceAll { text: String, cursor: usize },
    Noop,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
enum Operator {
    Delete { count: usize },
    Yank { count: usize },
    Change { count: usize },
    Object { around: bool },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) enum FindMotion {
    ForwardTo,
    ForwardBefore,
    BackwardTo,
    BackwardAfter,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct LastFind {
    motion: FindMotion,
    target: char,
    found_offset: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct PendingFindOperator {
    operator: Operator,
    motion: FindMotion,
    count: usize,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct Snapshot {
    text: String,
    cursor: usize,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Engine {
    pub text: String,
    pub cursor: usize,
    pub mode: Mode,
    pending_operators: Vec<Operator>,
    pending_count: Option<usize>,
    waiting_for_second_g: bool,
    waiting_for_find_motion: Option<FindMotion>,
    waiting_for_find_operator: Option<PendingFindOperator>,
    waiting_for_register: bool,
    pending_visual_object: Option<char>,
    selected_register: Option<char>,
    registers: Registers,
    visual_anchor: Option<usize>,
    last_change: Option<RepeatableChange>,
    last_find: Option<LastFind>,
    insert_recording: Option<InsertRecording>,
    undo_stack: Vec<Snapshot>,
    redo_stack: Vec<Snapshot>,
}

impl Default for Engine {
    fn default() -> Self {
        Self {
            text: String::new(),
            cursor: 0,
            mode: Mode::Insert,
            pending_operators: Vec::new(),
            pending_count: None,
            waiting_for_second_g: false,
            waiting_for_find_motion: None,
            waiting_for_find_operator: None,
            waiting_for_register: false,
            pending_visual_object: None,
            selected_register: None,
            registers: Registers::default(),
            visual_anchor: None,
            last_change: None,
            last_find: None,
            insert_recording: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }
}

impl Engine {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn mode(&self) -> Mode {
        self.mode.clone()
    }

    pub fn visual_range(&self) -> Option<(usize, usize)> {
        self.active_visual_range()
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        if !self.is_visual_mode() {
            self.visual_anchor = None;
        } else if self.visual_anchor.is_none() {
            self.visual_anchor = Some(self.cursor);
        }
        self.clamp_cursor_for_mode();
        self.reset_pending_state();
    }

    pub fn set_visual_selection(&mut self, start: usize, end: usize, linewise: bool) {
        self.mode = if linewise {
            Mode::VisualLine
        } else {
            Mode::VisualChar
        };
        self.visual_anchor = Some(start.min(self.text.len()));
        self.cursor = end.min(self.text.len());
        self.reset_pending_state();
    }

    pub fn apply(&mut self, event: InputEvent) -> Vec<EditOperation> {
        match event {
            InputEvent::SetText { text, cursor } => self.apply_set_text(text, cursor),
            InputEvent::TextInsert { text } => self.apply_text_insert(text),
            InputEvent::KeyPress {
                key,
                shift,
                control,
                ..
            } => self.apply_key_press(key, shift, control),
        }
    }

    fn apply_set_text(&mut self, text: String, cursor: usize) -> Vec<EditOperation> {
        self.text = text;
        self.cursor = cursor.min(self.text.len());
        self.visual_anchor = None;
        self.clamp_cursor_for_mode();
        self.reset_pending_state();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    fn apply_text_insert(&mut self, text: String) -> Vec<EditOperation> {
        if self.mode != Mode::Insert {
            return vec![EditOperation::Noop];
        }

        self.insert_record_text(&text);
        self.insert_text(text)
    }

    fn insert_text(&mut self, text: String) -> Vec<EditOperation> {
        if self.mode != Mode::Insert {
            return vec![EditOperation::Noop];
        }

        let safe_cursor = self.cursor.min(self.text.len());
        self.text.insert_str(safe_cursor, &text);
        self.cursor = safe_cursor + text.len();
        self.redo_stack.clear();

        vec![
            EditOperation::Insert {
                index: safe_cursor,
                text,
            },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    fn reset_pending_state(&mut self) {
        self.pending_operators.clear();
        self.pending_count = None;
        self.waiting_for_second_g = false;
        self.waiting_for_find_motion = None;
        self.waiting_for_find_operator = None;
        self.waiting_for_register = false;
        self.pending_visual_object = None;
    }

    pub(crate) fn push_operator(&mut self, operator: Operator) {
        self.pending_operators.push(operator);
    }

    pub(crate) fn maybe_pop_operator(&mut self) -> Option<Operator> {
        self.pending_operators.pop()
    }

    pub(crate) fn clear_operator(&mut self) {
        self.pending_operators.clear();
    }

    pub(crate) fn active_operator(&self) -> Option<Operator> {
        self.pending_operators.last().copied()
    }

    pub(crate) fn has_pending_base_operator(&self) -> bool {
        self.pending_operators.iter().any(|operator| {
            matches!(
                operator,
                Operator::Delete { .. } | Operator::Yank { .. } | Operator::Change { .. }
            )
        })
    }

    fn consume_selected_register(&mut self) -> Option<char> {
        self.selected_register.take()
    }

    fn enter_insert_before(&mut self, record: bool) -> Vec<EditOperation> {
        self.mode = Mode::Insert;
        self.visual_anchor = None;
        self.reset_pending_state();
        if record {
            self.start_insert_recording(InsertRepeatOrigin::InsertBefore);
        }
        vec![EditOperation::SetMode {
            mode: self.mode.clone(),
        }]
    }

    fn take_count_or_one(&mut self) -> usize {
        self.pending_count.take().unwrap_or(1)
    }

    fn is_visual_mode(&self) -> bool {
        matches!(self.mode, Mode::VisualChar | Mode::VisualLine)
    }

    fn clamp_cursor_for_mode(&mut self) {
        if self.mode != Mode::Normal {
            self.cursor = self.cursor.min(self.text.len());
            return;
        }

        if self.text.is_empty() {
            self.cursor = 0;
            return;
        }

        let line_start = line_start_offset(&self.text, self.cursor.min(self.text.len()));
        let line_end = line_end_offset(&self.text, self.cursor.min(self.text.len()));
        self.cursor = match last_character_offset_in_line(&self.text, line_start, line_end) {
            Some(last_offset) => self.cursor.min(last_offset),
            None => line_start,
        };
    }

    fn undo(&mut self) -> Vec<EditOperation> {
        let Some(snapshot) = self.undo_stack.pop() else {
            return vec![EditOperation::Noop];
        };

        self.redo_stack.push(Snapshot {
            text: self.text.clone(),
            cursor: self.cursor,
        });
        self.text = snapshot.text;
        self.cursor = snapshot.cursor.min(self.text.len());
        self.clamp_cursor_for_mode();

        vec![EditOperation::ReplaceAll {
            text: self.text.clone(),
            cursor: self.cursor,
        }]
    }

    fn redo(&mut self) -> Vec<EditOperation> {
        let Some(snapshot) = self.redo_stack.pop() else {
            return vec![EditOperation::Noop];
        };

        self.undo_stack.push(Snapshot {
            text: self.text.clone(),
            cursor: self.cursor,
        });
        self.text = snapshot.text;
        self.cursor = snapshot.cursor.min(self.text.len());
        self.clamp_cursor_for_mode();

        vec![EditOperation::ReplaceAll {
            text: self.text.clone(),
            cursor: self.cursor,
        }]
    }

    fn push_undo_snapshot(&mut self) {
        self.undo_stack.push(Snapshot {
            text: self.text.clone(),
            cursor: self.cursor,
        });
        if self.undo_stack.len() > 256 {
            let _ = self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }
}

#[cfg(feature = "ffi")]
pub struct EngineHandle {
    engine: Engine,
}

#[cfg(feature = "ffi")]
#[unsafe(no_mangle)]
pub extern "C" fn rymi_engine_new() -> *mut EngineHandle {
    Box::into_raw(Box::new(EngineHandle {
        engine: Engine::default(),
    }))
}

#[cfg(feature = "ffi")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rymi_engine_free(handle: *mut EngineHandle) {
    if handle.is_null() {
        return;
    }
    unsafe {
        drop(Box::from_raw(handle));
    }
}

#[cfg(feature = "ffi")]
#[derive(Serialize)]
struct ErrorMessage<'a> {
    error: &'a str,
}

#[cfg(feature = "ffi")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rymi_engine_apply_json(
    handle: *mut EngineHandle,
    event_json: *const c_char,
) -> *mut c_char {
    if handle.is_null() || event_json.is_null() {
        return to_c_string(&ErrorMessage {
            error: "null pointer",
        });
    }

    let event_json = unsafe { CStr::from_ptr(event_json) };
    let event_json = match event_json.to_str() {
        Ok(value) => value,
        Err(_) => {
            return to_c_string(&ErrorMessage {
                error: "invalid utf-8",
            });
        }
    };

    let event: InputEvent = match serde_json::from_str(event_json) {
        Ok(value) => value,
        Err(_) => {
            return to_c_string(&ErrorMessage {
                error: "invalid json",
            });
        }
    };

    let handle = unsafe { &mut *handle };
    let operations = handle.engine.apply(event);
    to_c_string(&operations)
}

#[cfg(feature = "ffi")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rymi_string_free(value: *mut c_char) {
    if value.is_null() {
        return;
    }
    unsafe {
        drop(CString::from_raw(value));
    }
}

#[cfg(feature = "ffi")]
fn to_c_string<T: Serialize>(value: &T) -> *mut c_char {
    let serialized = match serde_json::to_string(value) {
        Ok(result) => result,
        Err(_) => String::from("{\"error\":\"serialization failure\"}"),
    };

    match CString::new(serialized) {
        Ok(value) => value.into_raw(),
        Err(_) => match CString::new("{\"error\":\"nul byte\"}") {
            Ok(value) => value.into_raw(),
            Err(_) => std::ptr::null_mut(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{EditOperation, Engine, InputEvent, Mode};

    fn key(engine: &mut Engine, value: &str, shift: bool, control: bool) {
        let _ = engine.apply(InputEvent::KeyPress {
            key: value.to_string(),
            shift,
            control,
            option: false,
            command: false,
        });
    }

    fn key_ops(engine: &mut Engine, value: &str, shift: bool, control: bool) -> Vec<EditOperation> {
        engine.apply(InputEvent::KeyPress {
            key: value.to_string(),
            shift,
            control,
            option: false,
            command: false,
        })
    }

    fn text(engine: &mut Engine, value: &str) {
        let _ = engine.apply(InputEvent::TextInsert {
            text: value.to_string(),
        });
    }

    enum Step {
        Key(&'static str, bool, bool),
        Text(&'static str),
    }

    fn run_sequence(engine: &mut Engine, steps: &[Step]) {
        for step in steps {
            match step {
                Step::Key(key_value, shift, control) => key(engine, key_value, *shift, *control),
                Step::Text(text_value) => text(engine, text_value),
            }
        }
    }

    #[test]
    fn set_text_replaces_buffer_and_cursor() {
        let mut engine = Engine::default();
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc"),
            cursor: 1,
        });
        assert_eq!(engine.text, "abc");
        assert_eq!(engine.cursor, 1);
    }

    #[test]
    fn visual_line_transitions_from_normal() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        key(&mut engine, "v", true, false);
        assert_eq!(engine.mode, Mode::VisualLine);
    }

    #[test]
    fn h_and_l_move_cursor() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc"),
            cursor: 1,
        });
        key(&mut engine, "l", false, false);
        key(&mut engine, "h", false, false);
        assert_eq!(engine.cursor, 1);
    }

    #[test]
    fn motions_w_b_e_and_counts_work() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("one two three"),
            cursor: 0,
        });

        key(&mut engine, "w", false, false);
        assert_eq!(engine.cursor, 4);
        key(&mut engine, "e", false, false);
        assert_eq!(engine.cursor, 6);
        key(&mut engine, "b", false, false);
        assert_eq!(engine.cursor, 4);
        key(&mut engine, "2", false, false);
        key(&mut engine, "w", false, false);
        assert_eq!(engine.cursor, 12);
    }

    #[test]
    fn e_treats_punctuation_as_separate_word() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("foo, bar"),
            cursor: 0,
        });

        key(&mut engine, "e", false, false);
        assert_eq!(engine.cursor, 2);
        key(&mut engine, "e", false, false);
        assert_eq!(engine.cursor, 3);
        key(&mut engine, "e", false, false);
        assert_eq!(engine.cursor, 7);
    }

    #[test]
    fn w_treats_punctuation_as_separate_word() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("foo, bar"),
            cursor: 0,
        });

        key(&mut engine, "w", false, false);
        assert_eq!(engine.cursor, 3);
        key(&mut engine, "w", false, false);
        assert_eq!(engine.cursor, 5);
    }

    #[test]
    fn line_navigation_gg_g_and_dollar_zero() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("a\nbbb\ncc"),
            cursor: 0,
        });

        key(&mut engine, "g", true, false);
        assert_eq!(engine.cursor, 6);
        key(&mut engine, "4", true, false);
        assert_eq!(engine.cursor, 7);
        key(&mut engine, "0", false, false);
        assert_eq!(engine.cursor, 6);
        key(&mut engine, "2", false, false);
        key(&mut engine, "g", false, false);
        key(&mut engine, "g", false, false);
        assert_eq!(engine.cursor, 2);
    }

    #[test]
    fn dd_and_yy_p_with_count_work() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("a\nb\nc\n"),
            cursor: 0,
        });
        key(&mut engine, "2", false, false);
        key(&mut engine, "d", false, false);
        key(&mut engine, "d", false, false);
        assert_eq!(engine.text, "c\n");

        let _ = engine.apply(InputEvent::SetText {
            text: String::from("a\nb\n"),
            cursor: 0,
        });
        key(&mut engine, "2", false, false);
        key(&mut engine, "y", false, false);
        key(&mut engine, "y", false, false);
        key(&mut engine, "p", false, false);
        assert_eq!(engine.text, "a\na\nb\nb\n");
    }

    #[test]
    fn undo_redo_roundtrip() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc"),
            cursor: 1,
        });

        key(&mut engine, "x", false, false);
        assert_eq!(engine.text, "ac");
        key(&mut engine, "u", false, false);
        assert_eq!(engine.text, "abc");
        key(&mut engine, "r", false, true);
        assert_eq!(engine.text, "ac");
    }

    #[test]
    fn a_enters_insert_after_cursor() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc"),
            cursor: 1,
        });

        key(&mut engine, "a", false, false);
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.cursor, 2);
    }

    #[test]
    fn o_and_shift_o_open_lines() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc\n"),
            cursor: 1,
        });

        key(&mut engine, "o", false, false);
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.text, "abc\n\n");

        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc\n"),
            cursor: 1,
        });
        engine.mode = Mode::Normal;
        key(&mut engine, "o", true, false);
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.text, "\nabc\n");
    }

    #[test]
    fn o_and_shift_o_preserve_indentation() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("  abc\nnext\n"),
            cursor: 3,
        });

        key(&mut engine, "o", false, false);
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.text, "  abc\n  \nnext\n");
        assert_eq!(engine.cursor, 8);

        let _ = engine.apply(InputEvent::SetText {
            text: String::from("  abc\nnext\n"),
            cursor: 3,
        });
        engine.mode = Mode::Normal;

        key(&mut engine, "o", true, false);
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.text, "  \n  abc\nnext\n");
        assert_eq!(engine.cursor, 2);
    }

    #[test]
    fn escape_from_insert_clamps_cursor_in_normal() {
        let mut engine = Engine::default();
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc"),
            cursor: 3,
        });

        key(&mut engine, "escape", false, false);
        assert_eq!(engine.mode, Mode::Normal);
        assert_eq!(engine.cursor, 2);
    }

    #[test]
    fn multibyte_offsets_move_safely() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("a🙂b"),
            cursor: 1,
        });

        key(&mut engine, "l", false, false);
        assert_eq!(engine.cursor, 5);
        key(&mut engine, "l", false, false);
        assert_eq!(engine.cursor, 5);
        key(&mut engine, "h", false, false);
        assert_eq!(engine.cursor, 1);
    }

    #[test]
    fn shift_a_enters_insert_at_line_end() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc\nzzz"),
            cursor: 1,
        });

        key(&mut engine, "a", true, false);
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.cursor, 3);
    }

    #[test]
    fn shift_i_enters_insert_at_line_indent() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("  abc"),
            cursor: 4,
        });

        key(&mut engine, "i", true, false);
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.cursor, 2);
    }

    #[test]
    fn shift_p_pastes_before_current_line_for_linewise_register() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("a\nb\n"),
            cursor: 2,
        });

        key(&mut engine, "y", false, false);
        key(&mut engine, "y", false, false);
        key(&mut engine, "p", true, false);
        assert_eq!(engine.text, "a\nb\nb\n");
    }

    #[test]
    fn count_x_deletes_multiple_characters() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abcdef"),
            cursor: 1,
        });

        key(&mut engine, "3", false, false);
        key(&mut engine, "x", false, false);
        assert_eq!(engine.text, "aef");
        assert_eq!(engine.cursor, 1);
    }

    #[test]
    fn g_and_gg_on_trailing_newline_buffer() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("a\nb\n"),
            cursor: 0,
        });

        key(&mut engine, "g", true, false);
        assert_eq!(engine.cursor, 4);
        key(&mut engine, "g", false, false);
        key(&mut engine, "g", false, false);
        assert_eq!(engine.cursor, 0);
    }

    #[test]
    fn dw_deletes_word_from_cursor() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("one two three"),
            cursor: 0,
        });

        key(&mut engine, "d", false, false);
        key(&mut engine, "w", false, false);
        assert_eq!(engine.text, "two three");
        assert_eq!(engine.cursor, 0);
    }

    #[test]
    fn dw_does_not_delete_newline_at_end_of_line() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("foo\nbar"),
            cursor: 0,
        });

        key(&mut engine, "d", false, false);
        key(&mut engine, "w", false, false);
        assert_eq!(engine.text, "\nbar");
        assert_eq!(engine.cursor, 0);
    }

    #[test]
    fn dot_repeats_delete_char() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abcdef"),
            cursor: 0,
        });

        key(&mut engine, "x", false, false);
        key(&mut engine, ".", false, false);

        assert_eq!(engine.text, "cdef");
        assert_eq!(engine.cursor, 0);
    }

    #[test]
    fn dot_repeats_delete_word() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("one two three"),
            cursor: 0,
        });

        key(&mut engine, "d", false, false);
        key(&mut engine, "w", false, false);
        key(&mut engine, ".", false, false);

        assert_eq!(engine.text, "three");
        assert_eq!(engine.cursor, 0);
    }

    #[test]
    fn semicolon_after_t_reuses_last_found_offset() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abcabcabc"),
            cursor: 1,
        });

        key(&mut engine, "t", false, false);
        key(&mut engine, "a", false, false);
        key(&mut engine, ";", false, false);

        assert_eq!(engine.cursor, 5);
    }

    #[test]
    fn d_shift_f_deletes_backward_without_cursor_char() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abcdef"),
            cursor: 5,
        });

        key(&mut engine, "d", false, false);
        key(&mut engine, "f", true, false);
        key(&mut engine, "c", false, false);

        assert_eq!(engine.text, "abf");
        assert_eq!(engine.cursor, 2);
    }

    #[test]
    fn cw_changes_word_and_enters_insert() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("one two"),
            cursor: 0,
        });

        key(&mut engine, "c", false, false);
        key(&mut engine, "w", false, false);
        assert_eq!(engine.text, " two");
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.cursor, 0);
    }

    #[test]
    fn c2w_changes_two_words_and_enters_insert() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("one two three"),
            cursor: 0,
        });

        key(&mut engine, "2", false, false);
        key(&mut engine, "c", false, false);
        key(&mut engine, "w", false, false);
        assert_eq!(engine.text, " three");
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.cursor, 0);
    }

    #[test]
    fn cw_on_punctuation_preserves_following_space() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("todo: alpha"),
            cursor: 4,
        });

        key(&mut engine, "c", false, false);
        key(&mut engine, "w", false, false);
        text(&mut engine, "beta");
        key(&mut engine, "escape", false, false);

        assert_eq!(engine.text, "todobeta alpha");
        assert_eq!(engine.mode, Mode::Normal);
    }

    #[test]
    fn shift_d_deletes_to_line_end() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc def\nnext"),
            cursor: 4,
        });

        key(&mut engine, "d", true, false);
        assert_eq!(engine.text, "abc \nnext");
        assert_eq!(engine.cursor, 3);
    }

    #[test]
    fn shift_c_changes_to_line_end_and_enters_insert() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc def\nnext"),
            cursor: 4,
        });

        key(&mut engine, "c", true, false);
        assert_eq!(engine.text, "abc \nnext");
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.cursor, 4);
    }

    #[test]
    fn visual_char_d_deletes_selection() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc"),
            cursor: 0,
        });

        key(&mut engine, "v", false, false);
        key(&mut engine, "l", false, false);
        key(&mut engine, "d", false, false);
        assert_eq!(engine.text, "c");
        assert_eq!(engine.mode, Mode::Normal);
    }

    #[test]
    fn visual_line_yank_then_p_pastes_linewise() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("a\nb\nc\n"),
            cursor: 2,
        });

        key(&mut engine, "v", true, false);
        key(&mut engine, "j", false, false);
        key(&mut engine, "y", false, false);
        key(&mut engine, "p", false, false);
        assert_eq!(engine.text, "a\nb\nb\nc\nc\n");
    }

    #[test]
    fn visual_p_replaces_selection_with_register() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc def"),
            cursor: 0,
        });

        key(&mut engine, "x", false, false);
        key(&mut engine, "v", false, false);
        key(&mut engine, "l", false, false);
        key(&mut engine, "p", false, false);
        assert_eq!(engine.text, "a def");
        assert_eq!(engine.mode, Mode::Normal);
    }

    #[test]
    fn visual_char_c_changes_selection_and_enters_insert() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc"),
            cursor: 0,
        });

        key(&mut engine, "v", false, false);
        key(&mut engine, "l", false, false);
        key(&mut engine, "c", false, false);
        assert_eq!(engine.text, "c");
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.cursor, 0);
    }

    #[test]
    fn visual_line_d_handles_eof_without_trailing_newline() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("a\nb"),
            cursor: 2,
        });

        key(&mut engine, "v", true, false);
        key(&mut engine, "d", false, false);
        assert_eq!(engine.text, "a\n");
        assert_eq!(engine.mode, Mode::Normal);
        assert_eq!(engine.cursor, 2);
    }

    #[test]
    fn visual_line_c_handles_eof_without_trailing_newline() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("a\nb"),
            cursor: 2,
        });

        key(&mut engine, "v", true, false);
        key(&mut engine, "c", false, false);
        assert_eq!(engine.text, "a\n");
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.cursor, 2);
    }

    #[test]
    fn visual_mode_motion_emits_selection_operation() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abcdef"),
            cursor: 1,
        });

        let operations = key_ops(&mut engine, "v", false, false);
        assert!(operations
            .iter()
            .any(|operation| matches!(operation, EditOperation::SetSelection { .. })));

        let operations = key_ops(&mut engine, "l", false, false);
        assert!(operations
            .iter()
            .any(|operation| matches!(operation, EditOperation::SetSelection { .. })));
    }

    #[test]
    fn golden_quick_capture_change_and_append_workflow() {
        let mut engine = Engine::default();

        run_sequence(
            &mut engine,
            &[
                Step::Text("todo: alpha"),
                Step::Key("escape", false, false),
                Step::Key("0", false, false),
                Step::Key("w", false, false),
                Step::Key("c", false, false),
                Step::Key("w", false, false),
                Step::Text("beta"),
                Step::Key("escape", false, false),
                Step::Key("a", true, false),
                Step::Text("!"),
                Step::Key("escape", false, false),
            ],
        );

        assert_eq!(engine.text, "todobeta alpha!");
        assert_eq!(engine.mode, Mode::Normal);
    }

    #[test]
    fn golden_visual_line_duplicate_workflow() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("meet\nship\nlearn\n"),
            cursor: 5,
        });

        run_sequence(
            &mut engine,
            &[
                Step::Key("v", true, false),
                Step::Key("j", false, false),
                Step::Key("y", false, false),
                Step::Key("p", false, false),
            ],
        );

        assert_eq!(engine.text, "meet\nship\nship\nlearn\nlearn\n");
        assert_eq!(engine.mode, Mode::Normal);
    }
}
